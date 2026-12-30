use super::super::files::tests::{Folder, bytes};
use super::*;

fn key(i: u32) -> Key {
    let mut key = [7; KEY];
    key[..4].copy_from_slice(&i.to_le_bytes());
    Key(key)
}

fn new(i: u32, n: usize) -> New {
    New { key: key(i), name: format!("g:\\{i}.x").into(), bytes: bytes(n, i) }
}

fn there(store: &Store, i: u32, n: usize) -> bool {
    let mut out = vec![0; n + 5];
    let got = store.get(&key(i), &format!("g:\\{i}.x"), &mut out, &mut Vec::new());
    got.is_some_and(|got| got == n && out[..n] == bytes(n, i) && out[n..] == [0; 5])
}

/// Those kept by the versions before this one are still good: both files begin as they did.
#[test]
fn the_files_begin_as_they_always_did() {
    let known = "6c617270206473746f726167650000008a35770443ef2dee53f75ab9e21b3e6d5a159a54732db122db60b2a6f305805f";
    assert_eq!(start().iter().map(|byte| format!("{byte:02x}")).collect::<String>(), known);
}

#[test]
fn what_is_kept_is_there_the_next_time() {
    let folder = Folder::new("kept");
    let most = 1 << 20;
    {
        let store = Store::open(&folder.0, most).unwrap();
        assert!(!there(&store, 1, 1000));
        store.write(&[new(1, 1000), new(2, 70_000), new(1, 1000)]).unwrap();
        store.write(&[new(3, 0), new(2, 70_000)]).unwrap();
        assert!(there(&store, 1, 1000) && there(&store, 2, 70_000) && there(&store, 3, 0) && !there(&store, 4, 10));
        assert_eq!(store.new.load(Relaxed), 3);
        // Another name, or too little room: not that one.
        assert_eq!(store.get(&key(2), "g:\\2.x", &mut [0; 100], &mut Vec::new()), None);
    }
    let store = Store::open(&folder.0, most).unwrap();
    assert!(there(&store, 1, 1000) && there(&store, 2, 70_000) && there(&store, 3, 0));
    assert_eq!(store.get(&key(1), "g:\\other", &mut [0; 1000], &mut Vec::new()), None);
    // No more than it may have: what is too large never, and else one goes that lies where nothing was used for the longest time.
    store.write(&[new(5, 900_000), new(7, 1 << 20)]).unwrap();
    assert!(there(&store, 5, 900_000) && !there(&store, 7, 1 << 20));
    store.write(&[new(6, 100_000)]).unwrap();
    assert!(there(&store, 6, 100_000) && !there(&store, 5, 900_000));
    // (The first went when it was asked for by another name.)
    assert!(there(&store, 2, 70_000) && there(&store, 3, 0) && !there(&store, 1, 1000));
}

/// A full one goes on at the beginning, over the oldest, in this run and the next ones.
#[test]
fn the_oldest_go_when_it_is_full() {
    let folder = Folder::new("lap");
    let (most, n) = (1 << 20, 10_000);
    let of = |store: &Store| (0..2000).filter(|&i| there(store, i, n)).collect::<Vec<_>>();
    let sizes = || ["data.bin", "index.bin"].map(|name| std::fs::metadata(folder.0.join(name)).unwrap().len());
    let mut next = 0;
    for run in 0..20 {
        let store = Store::open(&folder.0, most).unwrap();
        let had = of(&store);
        for _ in 0..90 {
            store.write(&[new(next, n)]).unwrap();
            next += 1;
        }
        let has = of(&store);
        assert!(has.len() as u32 >= next.min(95), "run {run}: {}", has.len());
        // Always the latest ones, without a gap, and what the last run left is there at the start of this one.
        assert_eq!(has, (next - has.len() as u32..next).collect::<Vec<_>>(), "run {run}");
        assert!(had.last().is_none_or(|&last| last == next - 91), "run {run}");
        assert!(sizes()[0] <= most);
    }
    // The entries of what is long gone are dropped now and then.
    assert!(next == 1800 && sizes()[1] < (START + 1800 * ENTRY) as u64, "{:?}", sizes());
    // With less room than it has, the rest goes at once.
    let store = Store::open(&folder.0, most / 4).unwrap();
    let left = of(&store);
    assert!(sizes()[0] <= most / 4 && (20..27).contains(&left.len()), "{left:?}");
    store.write(&[new(1999, n)]).unwrap();
    assert!(there(&store, 1999, n) && sizes()[0] <= most / 4);
}

/// In a small one that is rather full, what is large has to come twice.
#[test]
fn what_comes_once_does_not_push_others_out() {
    let folder = Folder::new("once");
    let mut store = Store::open(&folder.0, 1 << 20).unwrap();
    store.once = Once::new(true);
    let waits = |store: &Store| lock(&store.queue).new.len();
    store.keep(key(1), "g:\\1.x", &bytes(70_000, 1));
    assert_eq!(waits(&store), 1, "there is room");
    store.write(&[new(2, 700_000)]).unwrap();
    store.keep(key(3), "g:\\3.x", &bytes(70_000, 3));
    assert_eq!(waits(&store), 1);
    store.keep(key(3), "g:\\3.x", &bytes(70_000, 3));
    store.keep(key(4), "g:\\4.x", &bytes(60_000, 4));
    assert_eq!(waits(&store), 3, "the second time, and what is small");
    store.once = Once::new(false);
    store.keep(key(5), "g:\\5.x", &bytes(70_000, 5));
    assert_eq!(waits(&store), 4);
    // Any store is choosy once the disk is full, unless the player does not want that.
    store.full.store(true, Relaxed);
    store.keep(key(6), "g:\\6.x", &bytes(70_000, 6));
    assert_eq!(waits(&store), 4);
    store.once = Once::never();
    store.keep(key(6), "g:\\6.x", &bytes(70_000, 6));
    assert_eq!(waits(&store), 5);
}

/// What was used stays, and what nobody asked for goes, whichever was written first. The next run begins with the order of writing.
#[test]
fn what_was_not_used_goes_first() {
    let folder = Folder::new("used");
    let (most, n) = (1 << 20, 60_000);
    {
        let store = Store::open(&folder.0, most).unwrap();
        // Four in each quarter of it, and a little of the next.
        for i in 0..17 {
            store.write(&[new(i, n)]).unwrap();
        }
        assert!((0..17).all(|i| there(&store, i, n)));
        for i in [0, 1, 2, 3, 9, 10] {
            assert!(there(&store, i, n));
        }
        // The second quarter was used longest ago; then the last one, where it wrote before.
        for i in 20..24 {
            store.write(&[new(i, n)]).unwrap();
        }
        let has: Vec<u32> = (0..24).filter(|&i| store.has(&key(i))).collect();
        assert!((0..4).all(|i| has.contains(&i)) && has.contains(&9) && has.contains(&10) && (20..24).all(|i| has.contains(&i)), "{has:?}");
        assert!(![5, 6, 7].iter().any(|i| has.contains(i)), "{has:?}");
        assert!(std::fs::metadata(folder.0.join("data.bin")).unwrap().len() <= most);
    }
    let store = Store::open(&folder.0, most).unwrap();
    // (Two go where the last run wrote; the third over what was written first, and with its longer name a byte into the one behind that.)
    store.write(&[new(30, n), new(31, n), new(32, n)]).unwrap();
    assert!((20..24).chain(30..33).all(|i| there(&store, i, n)));
    assert_eq!([0, 1, 2, 3].map(|i| store.has(&key(i))), [false, false, true, true]);
}

/// On a disk with less free than is to stay nothing more is taken, and what is there stays as it is.
#[test]
fn a_disk_that_is_rather_full_is_left_alone() {
    let folder = Folder::new("little");
    let mut store = Store::open(&folder.0, 1 << 30).unwrap();
    store.write(&[new(1, 1000)]).unwrap();
    store.stays = u64::MAX / 2;
    let size = || std::fs::metadata(folder.0.join("data.bin")).unwrap().len();
    let had = size();
    assert!(store.write(&[new(2, 1000)]).is_err() && store.full.load(Relaxed));
    assert!(there(&store, 1, 1000) && !store.has(&key(2)) && size() == had);
}

#[test]
fn the_place_for_the_next_ones() {
    let used = Used::new(1000);
    assert_eq!((used.stretch, used.last.len()), (250, 4));
    for at in [100, 300, 600, 900, 10] {
        used.at(at);
    }
    // (Its first bytes are the file's beginning.)
    assert_eq!(used.oldest(100, 900, 1000), Some((250, 500)));
    assert_eq!(used.oldest(100, 300, 1000), Some((500, 750)), "not where it writes now");
    assert_eq!(used.oldest(400, 900, 1000), Some((250, 750)), "over two of them");
    assert_eq!(used.oldest(990, 900, 1000), None);
    assert_eq!(used.oldest(150, 100, 380), Some((START as u64, 250)), "the last one ends too soon");
}

/// However the last run ended, what was whole is there, and what comes next is whole.
#[test]
fn a_torn_end_is_cut_off() {
    let folder = Folder::new("torn");
    let sizes = |folder: &Folder| ["data.bin", "index.bin"].map(|name| std::fs::metadata(folder.0.join(name)).unwrap().len());
    Store::open(&folder.0, 1 << 30).unwrap().write(&[new(1, 1000), new(2, 2000)]).unwrap();
    let whole = sizes(&folder);
    // Bytes of a third texture without its entry, and half an entry.
    for (name, more) in [("data.bin", 777), ("index.bin", 30)] {
        use std::io::Write;
        OpenOptions::new().append(true).open(folder.0.join(name)).unwrap().write_all(&vec![9; more]).unwrap();
    }
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    assert!(sizes(&folder) == whole && there(&store, 1, 1000) && there(&store, 2, 2000));
    store.write(&[new(3, 3000)]).unwrap();
    drop(store);
    // An entry whose texture never arrived.
    let data = OpenOptions::new().write(true).open(folder.0.join("data.bin")).unwrap();
    data.set_len(sizes(&folder)[0] - 1).unwrap();
    drop(data);
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    assert!(there(&store, 1, 1000) && there(&store, 2, 2000) && !there(&store, 3, 3000));
    store.write(&[new(3, 3000), new(4, 4000)]).unwrap();
    drop(store);
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    assert!((1..=4).all(|i| there(&store, i, i as usize * 1000)));
}

/// A texture that is not what it was is not given out, and the next one in its place is.
#[test]
fn wrong_bytes_are_found() {
    let folder = Folder::new("wrong");
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    store.write(&[new(1, 1000), new(2, 2000)]).unwrap();
    let place = store.known.read().unwrap()[&key(1)];
    write_at(&lock(&store.files).data, &[!bytes(1000, 1)[500]], place.at + place.all() as u64 - 500).unwrap();
    assert!(!there(&store, 1, 1000) && there(&store, 2, 2000) && !store.known.read().unwrap().contains_key(&key(1)));
    store.write(&[new(1, 1000)]).unwrap();
    assert!(there(&store, 1, 1000));
    drop(store);
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    assert!(there(&store, 1, 1000) && there(&store, 2, 2000));
}

/// Other unpacking code: nothing of the old one's is used.
#[test]
fn another_beginning_starts_anew() {
    let folder = Folder::new("anew");
    Store::open(&folder.0, 1 << 30).unwrap().write(&[new(1, 1000)]).unwrap();
    let index = OpenOptions::new().write(true).open(folder.0.join("index.bin")).unwrap();
    write_at(&index, &[1], 20).unwrap();
    drop(index);
    let store = Store::open(&folder.0, 1 << 30).unwrap();
    assert!(!there(&store, 1, 1000));
    assert_eq!(lock(&store.files).ends, [START as u64; 2]);
    store.write(&[new(1, 1000)]).unwrap();
    assert!(there(&store, 1, 1000));
}

/// What the thread that writes is given it writes, and the count of what waits goes down again.
#[test]
fn what_is_handed_over_is_written() {
    let folder = Folder::new("handed");
    let store: &'static Store = Box::leak(Box::new(Store::open(&folder.0, 1 << 30).unwrap()));
    std::thread::spawn(|| store.work());
    for i in 1..50 {
        store.keep(key(i), &format!("g:\\{i}.x"), &bytes(i as usize * 100, i));
    }
    store.keep(key(99), "g:\\99.x", &vec![0; WAITING]);
    let began = std::time::Instant::now();
    while lock(&store.queue).bytes != 0 || store.new.load(Relaxed) < 49 {
        assert!(began.elapsed().as_secs() < 20);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!((1..50).all(|i| there(store, i, i as usize * 100)));
}

/// Textures the versions before this one unpacked are found by the same key, and unpacking them here gives the same bytes. Nothing is written.
#[test]
#[ignore = "needs the game's folder (VCRR_TEST_GAME) and one with textures kept earlier (VCRR_TEST_UNPACKED)"]
fn earlier_versions_kept_the_same() {
    let from = |name: &str| std::path::PathBuf::from(std::env::var(name).unwrap());
    let (game, kept) = (from("VCRR_TEST_GAME"), from("VCRR_TEST_UNPACKED"));
    let index = std::fs::read(kept.join("index.bin")).unwrap();
    let data = std::fs::File::open(kept.join("data.bin")).unwrap();
    assert_eq!(index[..START], start());
    let entries: Vec<_> = index[START..].chunks_exact(ENTRY).filter_map(Place::of).collect();
    let tables = bcpack::Tables::builtin().unwrap();
    let mut files: HashMap<String, File> = HashMap::new();
    let mut formats = [0; 8];
    for (key, place) in entries.iter().step_by((entries.len() / 1500).max(1)) {
        let mut all = vec![0; place.all()];
        data.seek_read(&mut all, place.at).unwrap();
        let name = String::from_utf8(all[HEAD..HEAD + place.name as usize].to_vec()).unwrap();
        assert!(all.starts_with(&place.head(key, &name)));
        let file = files.entry(name.clone()).or_insert_with(|| {
            let path = game.join(name.strip_prefix("g:\\").unwrap());
            File::open(&path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>(), &name).unwrap()
        });
        let word = |at: usize| u32::from_le_bytes(key.0[at..at + 4].try_into().unwrap());
        let (at, stored, bytes, format) = (u64::from_le_bytes(key.0[24..32].try_into().unwrap()), word(32), word(40), (word(44) >> 1) as u8);
        assert_eq!(*key, Key::new(file, at, stored, bytes, format), "{name} at {at:#x}");
        let (mut packed, mut out) = (vec![0; stored as usize], vec![0; bytes as usize]);
        file.read(at, &mut packed).unwrap();
        bcpack::decode(format, &packed, &mut out, &tables).unwrap();
        assert!(out[..place.bytes as usize] == all[place.all() - place.bytes as usize..], "{name} at {at:#x}, format {format}");
        formats[format as usize] += 1;
    }
    println!("{} entries of {} files, looked at by format: {formats:?}", entries.len(), files.len());
}

/// With the PC short of memory, what waits for the disk goes; what comes later is kept again.
#[test]
fn what_waits_goes_when_memory_is_short() {
    let folder = Folder::new("short");
    let store = Store::open(&folder.0, 1 << 20).unwrap();
    for i in 1..=3 {
        store.keep(key(i), "a.x", &bytes(1000, i));
    }
    let waits = |store: &Store| {
        let queue = lock(&store.queue);
        (queue.new.len(), queue.bytes)
    };
    assert_eq!(waits(&store), (3, 3000));
    store.let_go();
    store.let_go();
    assert_eq!(waits(&store), (0, 0));
    store.keep(key(4), "a.x", &bytes(10, 4));
    assert_eq!(waits(&store), (1, 10));
}
