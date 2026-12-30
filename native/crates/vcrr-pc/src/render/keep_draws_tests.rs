//! What mesh programs read, kept for a run outside the game: a draw with everything there is to keep, and with everything that may be missing.
use super::super::super::bindings::tests::MESH;
use super::super::super::records;
use super::super::super::resources::{Name, tests::buffer};
use super::*;

const TRIANGLE: &str = "
    struct V { float4 at : SV_Position; };
    [outputtopology(\"triangle\")] [numthreads(1, 1, 1)] void main(out vertices V v[3], out indices uint3 t[1]) {
        SetMeshOutputCounts(3, 1); t[0] = uint3(0, 1, 2);
        v[0].at = float4(-1, 1, 0.5, 1); v[1].at = float4(3, 1, 0.5, 1); v[2].at = float4(-1, -3, 0.5, 1); }";
const PLAIN: &str = "float4 main(float4 at : SV_Position) : SV_Target { return float4(0, 1, 0, 1); }";

#[test]
fn everything_a_mesh_program_reads_is_kept() {
    let (Some(triangle), Some(plain)) = (compiled("ms_6_5", TRIANGLE), compiled("ps_6_0", PLAIN)) else { return };
    let a = u32::from(TABLE_A);
    let programs = [
        (
            0x61,
            4,
            0,
            Data { words: vec![[0, u32::from(CONSTANTS), FROM_CONSTANTS, 1], [1, a, TABLE, 0]], roots: [vec![], vec![ROOT_SRV], vec![]], ..Data::of(MESH) }.written(),
            triangle,
        ),
        (0x62, 2, 0, Data::of(PIXEL).written(), plain),
    ];
    let mut object = drawing(3, 0x62, true);
    object.programs[0] = (7, 0x61);
    object.parts.retain(|p| p.0 != 12);
    let Some(mut d) = Desk::new("keeps", &programs, &[object]) else { return };
    let folder = std::env::temp_dir().join(format!("vcrr-keeps-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let asks = folder.join("asks.txt");
    // (Entry 2 has nothing in it, entry 9 is past the table; number 500 is a view nobody made.)
    std::fs::write(&asks, "0000000000000061 0.0 0.1 0.2 0.3 0.9\nfollow 0000000000000061 0.0 16 4 8 2\n").unwrap();
    // SAFETY: the tests of this package run one after the other, and nothing else asks for it.
    unsafe { std::env::set_var("VCRR_PC_RENDER_KEEP_DRAWS", &asks) };

    let pipeline = d.m.take(0x40);
    put(pipeline + 0x1d, 0x80u8);
    put(pipeline + 0x38, 1usize);
    let table = d.layout(4, &[(4, 0), (5, 1), (6, 2), (3, 3)], &[], &[]);
    let layout = d.m.take(0x90);
    put(layout + 0x30, table);
    put(layout + 0x50, [TABLE_A, 0xff, 0xff, 0xff]);
    put(layout + 0x56, [CONSTANTS, 2]);
    put(layout + 0x58, [ROOT_SRV, 1]);
    put(layout + 0x80, pipeline);
    d.set(at::LAYOUT, layout);
    d.set(at::PIPELINE, pipeline);
    d.set(at::TOPOLOGY, 4u32);
    let shape = |format, flags| [3, 0, 0, 0, 8, 0, 8, 1 | 1 << 16, format, 1, 0, 0, flags, 0u32];
    let [colour, depth, other] = [(28, TARGET), (40, DEPTH), (28, UNORDERED)].map(|(format, flags)| api::plain(shape(format, flags), 0));
    let (onto, deep) = (d.onto(0, colour, false, None), d.onto(0, depth, true, None));
    // Records as the engine has them: bytes that begin four bytes into something, a texture, numbers.
    d.r.textures.of(other, &shape(28, UNORDERED)).expect("a texture");
    let bytes = buffer(HIGH, 0x1000);
    for (place, object, words) in [
        (7, bytes, [39, 1, 0x1688, 0, 65, 0, 64, 0, 1, 0]),
        (33, other, [28, 4, 0x1688, 0, 0, 1, 0, 0, 0, 0]),
        (9, bytes, [2, 1, 0x1688, 0, 48, 0, 8, 0, 0, 0u32]),
    ] {
        put(d.record(place), records::of_object(false, Name::of(object), Some(&words), place).expect("room"));
        // SAFETY: just written.
        unsafe { d.r.views.record(place, d.record(place) as u64) };
    }
    d.set(at::TARGETS, onto);
    d.set(at::TARGET_COUNT, 1u32);
    d.set(at::DEPTH, deep);
    d.set(at::VIEWPORT, [0f32, 0.0, 8.0, 8.0, 0.0, 1.0]);
    d.set(at::SCISSOR, [0i32, 0, 8, 8]);
    [(4, 7), (5, 33), (3, 9)].iter().for_each(|&(slot, record)| d.bind(0, slot, d.record(record)));
    // (The view begins four bytes into this.)
    let said: Vec<u32> = [90, 0, 33, 91, 500].into_iter().chain((5..80).map(|n| if n % 4 == 3 { 7000 + n } else { 0 })).collect();
    d.write(HIGH + 0x100, &said);
    d.write(HIGH + 0x600, &[1, 1, 1]);
    let (_, constants, shader, _) = Pipe::Graphics.values();
    d.set(constants, [5u32, 1234]);
    d.set(shader, HIGH + 0x204);

    let looks = crate::render::sheet::Programs::new(&d.gpu.device).unwrap();
    listing::begin(&d.gpu.device, &looks).unwrap();
    // SAFETY: the context is as the engine leaves it before each draw, and this is its thread.
    unsafe {
        d.rec.draw(Work::Groups { count: 1 });
        d.rec.draw(Work::Indirect { kind: 3, address: HIGH + 0x600 });
        d.rec.end();
    }
    drop(listing::end());
    assert_eq!((d.count(|c| &c.draws), d.count(|c| &c.left_out)), (2, 0), "{}", d.r.line());
    d.quiet();

    let kept = asks.with_file_name("asks.txt.kept").join("kept.txt");
    let began = Instant::now();
    while !kept.exists() && began.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
    let text = std::fs::read_to_string(&kept).expect("what was kept");
    let has = |what: &str| text.lines().filter(|l| l.contains(what)).count();
    for (what, times) in [
        ("DRAW 0000000000000061", 2),
        ("Groups { count: 1 }", 1),
        (" WORD 0 000004d2", 2),
        (" TABLE 1 0", 2),
        (" GROUPS BYTES ", 1),
        (" ROOT 3 BYTES ", 2),
        (" ENTRY 0.0 BYTES ", 2),
        (" ENTRY 0.1 TEXTURE ", 2),
        (" LOST ENTRY 0.2", 2),
        (" LOST ENTRY 0.9", 2),
        (" ENTRY 0.3 BYTES ", 2),
        // (What numbers name is looked up once.)
        (" NUMBER 33 TEXTURE ", 1),
        (" LOST NUMBER 500 ", 1),
    ] {
        assert_eq!(has(what), times, "{what:?} in\n{text}");
    }
    // The bytes themselves, by the number and the address the text gives.
    let number = |w: &str| u64::from_str_radix(w.trim_start_matches("0x"), 16).unwrap();
    let line = |start: &str| text.lines().find(|l| l.starts_with(start)).unwrap().split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let entry = line(" ENTRY 0.0 BYTES ");
    let item = line(&format!(" ITEM {} BYTES ", entry[3]));
    let bytes = std::fs::read(kept.with_file_name(format!("{}.bin", entry[3]))).unwrap();
    assert_eq!(bytes.len() as u64, number(&item[4]));
    let at = (number(&entry[4]) - number(&item[3])) as usize;
    assert_eq!(number(&entry[4]), HIGH + 0x104);
    let shown: Vec<u32> = bytes[at..at + 16].chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    assert_eq!(shown, said[1..5]);
    std::fs::remove_dir_all(&folder).unwrap();
}
