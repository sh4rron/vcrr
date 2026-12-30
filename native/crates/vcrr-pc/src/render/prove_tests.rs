//! Pairs of programs that are the same, nearly so and not, held against each other in the recorder's own lists.
use std::path::Path;

use super::super::super::records;
use super::super::prove::{asked_for, turns_anew, waits};
use super::*;

/// Adds to what is there, so a run that was not taken back shows; and puts each thread's place into a list, in an order of its own.
const WRITES: &str = "
    RWTexture2D<float4> picture : register(u0, space2);
    RWByteAddressBuffer list : register(u1, space2);
    [numthreads(8, 8, 1)] void main(uint2 p : SV_DispatchThreadID, uint i : SV_GroupIndex) {
        picture[p] = AS(picture[p] + float4(1, p / 7.0, 0.3));
        uint n;
        list.InterlockedAdd(0, 1, n);
        list.Store2(8 + 8 * (ORDER), p + 1); }";
const COLOUR: &str = "
    float4 main(float4 at : SV_Position, float4 colour : TEXCOORD0) : SV_Target { return AS(colour * float4(at.xy / 8, 0.5, 1)); }";
const LIST: u64 = HIGH + 0x4000;

fn lines(folder: &Path, of: usize) -> Vec<String> {
    let began = Instant::now();
    loop {
        let text = std::fs::read_to_string(folder.join("proofs.txt")).unwrap_or_default();
        if waits() == 0 && text.matches(" IN ALL ").count() == of {
            return text.lines().map(str::to_owned).collect();
        }
        assert!(began.elapsed() < Duration::from_secs(20), "{of} are waited for: {text}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// (Asked for by name, `-- --ignored`: it had the card hang once, while the copies it compares went before the card was through with them. Not beside a
/// game that somebody plays.)
#[test]
#[ignore = "on a card nobody else uses"]
fn a_program_of_ours_is_held_against_the_titles_own() {
    let write = |as_: &str, order: &str| compiled("cs_6_6", &format!("#define AS(x) ({as_})\n#define ORDER {order}\n{WRITES}"));
    let draw = |as_: &str| compiled("ps_6_0", &format!("#define AS(x) ({as_})\n{COLOUR}"));
    let (Some(places), Some(titles), Some(same), Some(near), Some(cut), Some(colour), Some(dark)) = (
        compiled("vs_6_0", PLACES),
        write("x", "i"),
        write("x", "63 - i"),
        write("x * 1.001", "i"),
        write("float4(asuint(uint4(x * 4))) / 4", "i"),
        draw("x"),
        draw("x * 0.9"),
    ) else {
        return;
    };
    let a = u32::from(TABLE_A);
    let writes = || Data { uavs: vec![[0, a, 0, 2], [1, a, 1, 11]], ..Data::of(COMPUTE) }.written();
    let vertex = Data { words: vec![[0, u32::from(CONSTANTS), FROM_CONSTANTS, 1]], ..Data::of(VERTEX) }.written();
    let pixel = || Data::of(PIXEL).written();
    let programs = [
        (0x51, 1, 0, vertex, places),
        (0x52, 2, 0, pixel(), dark),
        (0x52, 2, 82, pixel(), colour),
        (0x70, 3, 0, writes(), same),
        (0x70, 3, 82, writes(), titles.clone()),
        (0x71, 3, 0, writes(), near),
        (0x71, 3, 82, writes(), titles.clone()),
        (0x72, 3, 0, writes(), cut),
        (0x72, 3, 82, writes(), titles.clone()),
        // (Nobody wrote this one anew.)
        (0x73, 3, 0, writes(), titles),
    ];
    let compute = |hash| Object { programs: vec![(5, hash)], parts: vec![] };
    let objects = [drawing(3, 0x52, true), compute(0x70), compute(0x71), compute(0x72), compute(0x73)];
    let folder = std::env::temp_dir().join("vcrr_pc_render_test").join(format!("{}-proofs", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    let Some(mut d) = Desk::new("proofs", &programs, &objects) else { return };
    turns_anew();
    let seconds = asked_for(&pack("proofs-again", &programs), &folder);
    assert_eq!(seconds, [(0x70, 82), (0x71, 82), (0x72, 82)]);

    // What they write: a picture of four halves, and a list of bytes.
    let shape = |format, flags| [3, 0, 0, 0, 8, 0, 8, 1 | 1 << 16, format, 1, 0, 0, flags, 0u32];
    let picture = api::plain(shape(10, UNORDERED), 0);
    let bytes = api::buffer(LIST, 4096);
    let view = |slot: u32, object: usize, words: [u32; 10]| {
        put(d.record(slot), records::of_object(true, Name::of(object), Some(&words), 0).unwrap());
        // SAFETY: the record written above.
        unsafe { d.r.views.record(slot, d.record(slot) as u64) };
    };
    view(40, picture, [10, 4, 0, 0, 0, 0, 0, 0, 0, 0]);
    view(41, bytes, [39, 1, 0, 0, 256, 0, 0, 0, 1, 0]);
    let table = d.layout(2, &[], &[(2, 0), (3, 1)], &[]);
    let program: Vec<usize> = (2..=5usize)
        .map(|object| {
            let p = d.m.take(0x130);
            put(p + 0xe8, table);
            put(p + 0x108, [TABLE_A, 0xff, 0xff, 0xff]);
            put(p + 0x120, object);
            p
        })
        .collect();
    d.bind(1, 2, d.record(40));
    d.bind(1, 3, d.record(41));
    d.rec.first_use(picture, [0xffff; 3], true);
    d.write(HIGH + 0x2000, &[1, 1, 1]);
    // (The second forms are made beside; a call before that is ours alone.)
    let began = Instant::now();
    while [0x70, 0x71, 0x72].iter().any(|&h| d.r.programs.second(h, 82).is_none()) {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    let run = |d: &mut Desk, n: usize, indirect: Option<u64>| {
        d.write(LIST, &[0; 160]);
        d.r.frame();
        d.set(at::PROGRAM, program[n]);
        d.raise(engine::table_bits(0));
        // SAFETY: the context is as the engine leaves it before a dispatch, and this is its thread.
        unsafe { d.rec.dispatch([1, 1, 1], indirect) };
        d.rec.end();
        d.memory(LIST, 4)
    };
    // The game sees one run of ours: 64 in the list, and thread 0's place where ours puts it.
    assert_eq!(run(&mut d, 0, None), [64, 0, 8, 8]);
    let all = lines(&folder, 1);
    assert_eq!(all.len(), 3, "{all:#?}");
    assert!(all[0].contains("0000000000000070 Compute form 0 #0 | u0.0 tex") && all[0].contains(" | Same 64 of 64 written, ours 64"), "{}", all[0]);
    assert!(all[1].contains("u0.1 bytes 0x500004000+0x400") && all[1].contains(" | Set 129 of 256 written") && all[1].contains("the same things of 2 words"), "{}", all[1]);
    assert!(all[2].contains(" IN ALL Set | frame ") && all[2].contains("cs=0000000000000070 groups 1 1 1"), "{}", all[2]);
    // By the card's numbers; the picture has one of ours in it now and no more.
    assert_eq!(run(&mut d, 1, Some(HIGH + 0x2000)), [64, 0, 1, 1]);
    let all = lines(&folder, 2);
    assert!(all[3].contains(" | Near 64 of 64 written") && all[4].contains("| Same 129 of 256"), "{all:#?}");
    assert!(all[5].contains(" IN ALL Near ") && all[5].contains(" by the card's numbers [1, 1, 1]"), "{}", all[5]);
    assert!(all[3].contains("mean 2.000"), "what the title's own wrote was taken back: {}", all[3]);
    // One that cuts its numbers, as 7e39ed4b99383eeb.pixel did; it is kept, and the next one with all it read.
    run(&mut d, 2, None);
    let all = lines(&folder, 3);
    assert!(all[6].contains(" | Different 64 of 64 written") && all[8].contains(" KEPT in 0000000000000072-2"), "{all:#?}");
    let kept = folder.join("0000000000000072-2");
    let list = std::fs::read_to_string(kept.join("case.txt")).unwrap();
    assert!(list.contains("ITEM 0 written u0.0 tex") && list.contains("PART 0 format 10 8x8x1 rows 8 of 64 bytes"), "{list}");
    let [before, title, ours] = ["before", "title", "ours"].map(|n| std::fs::read(kept.join(format!("0-{n}.bin"))).unwrap());
    assert!(before.len() == 512 && title.len() == 512 && title != ours && before != title);
    // (Nothing is held against a program that is the title's.)
    run(&mut d, 3, None);
    run(&mut d, 2, None);
    let all = lines(&folder, 4);
    assert!(all.last().unwrap().contains(" KEPT in 0000000000000072-3"), "{all:#?}");

    // A draw: into the target and the depth.
    let onto = [(28, TARGET), (40, DEPTH)].map(|(format, flags)| api::plain(shape(format, flags), 0));
    let targets = [d.onto(0, onto[0], false, None), d.onto(0, onto[1], true, None)];
    d.set(at::TARGETS, targets[0]);
    d.set(at::TARGET_COUNT, 1u32);
    d.set(at::DEPTH, targets[1]);
    d.set(at::VIEWPORT, [0f32, 0.0, 8.0, 8.0, 0.0, 1.0]);
    d.set(at::SCISSOR, [0i32, 0, 8, 8]);
    let layout = d.m.take(0x90);
    put(layout + 0x50, [0xffu8; 4]);
    put(layout + 0x56, [CONSTANTS, 2]);
    d.set(at::LAYOUT, layout);
    let made = d.m.take(0x40);
    put(made + 0x1d, 0x80u8);
    put(made + 0x38, 1usize);
    d.set(at::PIPELINE, made);
    d.set(at::TOPOLOGY, 4u8);
    let corner = |x: f32, y: f32| [x, y, 1.0, 1.0, 1.0, 1.0].map(f32::to_bits);
    d.write(HIGH, &[corner(-1.0, 1.0), corner(3.0, 1.0), corner(-1.0, -3.0)].concat());
    let corners = d.m.take(0x40);
    put(corners + 0x38, HIGH);
    put(corners + 8, 72u32);
    put(corners + 0xc, 1u16);
    d.set(at::VERTEX, [corners, corners]);
    d.set(at::VERTEX_COUNT, 2u32);
    d.set(at::VERTEX_PLACE, [24u64, 8 << 32 | 24]);
    d.set(Pipe::Graphics.values().1, [0u32, 0.6f32.to_bits()]);
    let mut waited = 0;
    let all = loop {
        d.r.frame();
        // SAFETY: as above.
        unsafe { d.rec.draw(Work::Vertices { count: 3, instances: 1, first: 0 }) };
        d.rec.end();
        // (The pipeline with the title's program is made when the first draw asks.)
        let text = std::fs::read_to_string(folder.join("proofs.txt")).unwrap();
        if waits() == 0 && text.contains(" Pixel ") {
            break text.lines().map(str::to_owned).collect::<Vec<_>>();
        }
        waited += 1;
        assert!(waited < 2000, "{} {text}", d.r.line());
        std::thread::sleep(Duration::from_millis(5));
    };
    let of = |what: &str| all.iter().find(|l| l.contains("0000000000000052 Pixel") && l.contains(what)).unwrap_or_else(|| panic!("{what}: {all:#?}")).clone();
    // (Ours had drawn there before; nothing writes the depth.)
    assert!(of("o0 tex").contains(" | Different 64 of 64 written"), "{}", of("o0 tex"));
    assert!(of("o1 tex").contains(" | Same: nothing is written"), "{}", of("o1 tex"));
    assert!(of(" IN ALL Different ").contains("vs=0000000000000051 ps=0000000000000052 Vertices { count: 3"), "{}", of(" IN ALL "));
    turns_anew();
    d.rec.segment();
    // (The title's memory is read and written in one list here. It is made in a state of the older kind, which the debug layer goes on following.)
    let said: Vec<String> = d.gpu.complaints().into_iter().filter(|s| !(s.contains("CopyBufferRegion") && s.contains("'window 0x"))).collect();
    assert!(said.is_empty(), "{}", said.join(" | "));
    _ = std::fs::remove_dir_all(&folder);
}
