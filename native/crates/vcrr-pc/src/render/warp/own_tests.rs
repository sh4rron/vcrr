use super::super::ConsumedInput;
use super::super::foretell::translate;
use super::super::tests::test_view;
use super::*;
use crate::render::testgpu::{Gpu, committed};

const SIZE: [u32; 2] = [65, 37];
const PITCH: u32 = 512;
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

struct Scene<'a> {
    gpu: &'a Gpu,
    own: Own,
    picture: ID3D12Resource,
    into: ID3D12Resource,
    inputs: Inputs,
    buffer: ID3D12Resource,
    frame: u64,
}

impl<'a> Scene<'a> {
    fn new(gpu: &'a Gpu) -> Scene<'a> {
        let texture = |format| generate::texture(&gpu.device, &generate::plain(SIZE, format, D3D12_RESOURCE_FLAG_NONE)).unwrap();
        let copies = Arc::new(generate::Copies::for_tests(texture(DXGI_FORMAT_R32_FLOAT), texture(DXGI_FORMAT_R16G16_FLOAT)));
        let said = generate::Said { render: SIZE, inverted: true, ..generate::tests::SAID_SMALL };
        Scene {
            gpu,
            own: Own::default(),
            picture: texture(FORMAT),
            into: texture(FORMAT),
            inputs: Inputs { copies, said, moves: true, view: None, consumed: ConsumedInput::default() },
            buffer: committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(PITCH) * 37, D3D12_RESOURCE_FLAG_NONE),
            frame: 0,
        }
    }

    fn fill(&self, texture: &ID3D12Resource, format: DXGI_FORMAT, value: impl Fn(u32, u32) -> [u8; 4]) {
        let rows: Vec<u8> = (0..SIZE[1]).flat_map(|y| (0..PITCH / 4).map(move |x| (x, y))).flat_map(|(x, y)| value(x, y)).collect();
        self.gpu.write_buffer(&self.buffer, 0, &rows);
        self.gpu.copy_rows(texture, &self.buffer, format, SIZE, PITCH, true);
    }

    fn paint(&self, value: impl Fn(u32, u32) -> [u8; 4]) {
        self.fill(&self.picture, FORMAT, value);
    }

    fn put(&self, depth: impl Fn(u32, u32) -> f32) {
        self.fill(&self.inputs.copies.depth, DXGI_FORMAT_R32_FLOAT, |x, y| depth(x, y).to_le_bytes());
    }

    /// The next frame, drawn for `drawn` and shown to `to`.
    fn frame(&mut self, drawn: &View, to: View, deep: bool) -> impl Fn(usize, usize) -> [u8; 4] {
        let to = Target { view: to, deep, before: self.frame };
        self.frame += 1;
        self.inputs.consumed.frame_ns = self.frame;
        let picture = Picture { texture: &self.picture, size: SIZE, format: FORMAT };
        let (mut keeps, mut said) = (Keeps::new(), Ok(()));
        self.gpu.run(|l| said = self.own.record(&self.gpu.device, l, picture, &self.inputs, drawn, &to, false, &self.into, &mut keeps));
        said.unwrap();
        self.gpu.copy_rows(&self.into, &self.buffer, FORMAT, SIZE, PITCH, false);
        let bytes = self.gpu.read_buffer(&self.buffer, 0, u64::from(PITCH) * 37);
        move |x, y| {
            let at = y * PITCH as usize + x * 4;
            bytes[at..at + 4].try_into().unwrap()
        }
    }
}

/// The depth of something so many metres away, as the test's camera has it.
fn metres(view: &View, away: f64) -> f32 {
    (view.to_clip[3][2] / away - view.to_clip[2][2]) as f32
}

#[test]
fn a_turn_moves_the_picture_with_and_without_depth() {
    let Some(gpu) = Gpu::get() else { return };
    let mut scene = Scene::new(&gpu);
    let view = test_view([0.0; 3], 0.0, 0.0);
    let far = metres(&view, 10.0);
    scene.put(|_, _| far);
    scene.paint(|x, _| if x < 32 { BLUE } else { RED });
    for deep in [false, true, true, false] {
        let mut to = test_view([0.0; 3], 0.1, 0.0);
        if deep {
            translate(&mut to, [0.05, 0.0, 0.0]);
        }
        let at = scene.frame(&view, to, deep);
        assert_eq!((at(27, 18), at(30, 18)), (BLUE, RED), "with depth: {deep}");
        // What comes into view on the right is not black.
        assert_eq!(at(64, 18), RED);
    }
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

#[test]
fn the_hands_stay_and_what_is_far_goes() {
    let Some(gpu) = Gpu::get() else { return };
    let mut scene = Scene::new(&gpu);
    let view = test_view([0.0; 3], 0.0, 0.0);
    let (hand, wall) = (metres(&view, 0.4), metres(&view, 10.0));
    let is_hand = |x: u32, y: u32| (40..50).contains(&x) && y > 20;
    scene.put(|x, y| if is_hand(x, y) { hand } else { wall });
    scene.paint(|x, y| if is_hand(x, y) { GREEN } else if x < 32 { BLUE } else { RED });
    let at = scene.frame(&view, test_view([0.0; 3], 0.1, 0.0), true);
    assert_eq!((at(41, 30), at(48, 30)), (GREEN, GREEN));
    assert_eq!((at(27, 10), at(30, 10)), (BLUE, RED));
    // No second hand beside the hand.
    assert_eq!((at(34, 30), at(52, 30)), (RED, RED));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

#[test]
fn what_was_seen_behind_something_is_shown_again() {
    let Some(gpu) = Gpu::get() else { return };
    let mut scene = Scene::new(&gpu);
    let view = test_view([0.0; 3], 0.0, 0.0);
    let (post, wall) = (metres(&view, 1.5), metres(&view, 60.0));
    // At first the whole wall is seen, with a green stripe.
    let stripe = |x: u32| if (30..38).contains(&x) { GREEN } else { BLUE };
    scene.put(|_, _| wall);
    scene.paint(|x, _| stripe(x));
    let _ = scene.frame(&view, test_view([0.0; 3], 0.0, 0.001), true);
    // Then a post stands before the stripe.
    let is_post = |x: u32| (28..38).contains(&x);
    scene.put(|x, _| if is_post(x) { post } else { wall });
    scene.paint(|x, _| if is_post(x) { RED } else { stripe(x) });
    let _ = scene.frame(&view, view, true);
    // The eye goes to the right, so the post goes to the left and what it hid on its right is seen.
    let mut to = view;
    translate(&mut to, [0.15, 0.0, 0.0]);
    let at = scene.frame(&view, to, true);
    assert_eq!(at(30, 18), RED, "the post");
    assert_eq!(at(35, 18), GREEN, "the stripe, seen earlier");
    assert_eq!(at(40, 18), BLUE);
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}
