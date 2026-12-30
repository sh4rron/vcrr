// SPDX-License-Identifier: GPL-3.0-or-later
// PengVIn 0.3.3 (868b0c8, external/fog), adapted for Direct3D 12 by upstream in upstream (3392ea7e).
//! GPU readback of the fog filter's light and transmittance.
use std::sync::Arc;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::super::testgpu::{Gpu, committed};
use super::super::textures::{Tex, Textures, UNORDERED};
use super::*;

/// The passes and the menu switch are shared across tests.
pub(crate) static ONE: Mutex<()> = Mutex::new(());

/// A debug run must exercise the GPU and check its unfiltered diagnostics.
pub(in crate::render) fn available<T>(fixture: Option<T>) -> Option<T> {
    if std::env::var("VCRR_D3D_DEBUG").as_deref() == Ok("1") {
        assert!(fixture.is_some(), "fog tests require a D3D12 device and DXC");
    }
    fixture
}

pub(in crate::render) fn clean(gpu: &Gpu) {
    if std::env::var("VCRR_D3D_DEBUG").as_deref() == Ok("1") {
        gpu.device.cast::<ID3D12InfoQueue>().expect("D3D12 debug layer");
    }
    let complaints = gpu.complaints();
    assert!(complaints.is_empty(), "{}", complaints.join(" | "));
}

const PITCH: u32 = 1024;

fn made(all: &Textures, object: usize, [width, height]: [u32; 2], format: u32) -> Arc<Tex> {
    all.of(object, &[3, 0, 0, 0, width, 0, height, 1 | 1 << 16, format, 1, 0, 0, UNORDERED, 0]).unwrap()
}

fn fill(gpu: &Gpu, tex: &Tex, texel: impl Fn(u32, u32) -> u32) {
    let [width, height] = size(tex);
    let mut rows = vec![0u8; (PITCH * height) as usize];
    for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
        let at = (y * PITCH + 4 * x) as usize;
        rows[at..at + 4].copy_from_slice(&texel(x, y).to_le_bytes());
    }
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, rows.len() as u64, D3D12_RESOURCE_FLAG_NONE);
    gpu.write_buffer(&buffer, 0, &rows);
    gpu.copy_rows(&tex.resource, &buffer, DXGI_FORMAT(tex.format as i32), [width, height], PITCH, true);
}

fn texels(gpu: &Gpu, tex: &Tex) -> Vec<Vec<u32>> {
    let [width, height] = size(tex);
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, (PITCH * height).into(), D3D12_RESOURCE_FLAG_NONE);
    gpu.copy_rows(&tex.resource, &buffer, DXGI_FORMAT(tex.format as i32), [width, height], PITCH, false);
    let rows = gpu.read_buffer(&buffer, 0, (PITCH * height).into());
    let word = |x: u32, y: u32| u32::from_le_bytes(rows[(y * PITCH + 4 * x) as usize..][..4].try_into().unwrap());
    (0..height).map(|y| (0..width).map(|x| word(x, y)).collect()).collect()
}

/// Decode the red channel of an R9G9B9E5 sample.
pub(in crate::render) fn red(word: u32) -> f32 {
    (word & 511) as f32 * 2f32.powi((word >> 27) as i32 - 24)
}

fn light(v: f32) -> u32 {
    let e = v.log2().floor() as i32 + 1;
    let m = (v / 2f32.powi(e - 9)).round() as u32;
    m | m << 9 | m << 18 | ((e + 15) as u32) << 27
}

#[test]
fn a_pattern_of_four_points_in_fog_is_evened_out_and_edges_stay() {
    let _one = held(&ONE);
    let Some(gpu) = available(Gpu::get()) else { return };
    let all = Textures::new(&gpu.device).unwrap();
    const SIZE: [u32; 2] = [60, 34];
    let [lit, clear, depth] = [(0x100, 42), (0x200, 24), (0x300, 41)].map(|(o, f)| made(&all, o, SIZE, f));
    assert!(fog::fits(&lit, &clear, &depth).is_ok());
    assert!(fog::fits(&lit, &clear, &lit).is_err());
    assert!(fog::fits(&lit, &depth, &clear).is_err_and(|why| why.contains("formats")));
    assert!(fog::fits(&lit, &clear, &made(&all, 0x400, [30, 17], 41)).is_err_and(|why| why.contains("[30, 17]")));
    assert_eq!([0x982f_3ccc_d5c0_4294, 0xdb96_7f7b_25eb_a39a, 0xe1a4_af1d_3785_a7ab, 0xd997_8c76_c746_d809].map(fog::after), [Some(1), Some(0), Some(0), None]);

    // Every fourth row and column is four times as bright. A dark foreground object starts at x = 32.
    let new = |x: u32, y: u32| x % 4 == 1 || y % 4 == 2;
    let near = |x: u32| x >= 32;
    fill(&gpu, &lit, |x, y| if near(x) { light(0.001) } else { light(if new(x, y) { 4.0 } else { 1.0 }) });
    // The top two bits store the engine's confidence.
    fill(&gpu, &clear, |x, y| if near(x) { 0 } else { [800, 400][usize::from(new(x, y))] } | (x % 4) << 30);
    fill(&gpu, &depth, |x, _| if near(x) { 2f32 } else { 50.0 }.to_bits());
    gpu.run(|list| fog::record(&gpu.device, list, &lit, &clear, &depth, |_| true).unwrap());
    let (after, through) = (texels(&gpu, &lit), texels(&gpu, &clear));
    // The mean of four by four points, of which seven are new.
    let mean = (9.0 + 7.0 * 4.0) / 16.0;
    for (x, y) in (2..SIZE[1] - 2).flat_map(|y| (2..30).map(move |x| (x, y))) {
        let (v, c) = (red(after[y as usize][x as usize]), through[y as usize][x as usize]);
        assert!((v - mean).abs() < 0.02, "{x} {y}: {v}, not {mean}");
        assert!(((c & 1023) as f32 - (9.0 * 800.0 + 7.0 * 400.0) / 16.0).abs() < 2.0, "{x} {y}: {}", c & 1023);
        assert_eq!(c >> 30, x % 4, "{x} {y}");
    }
    // Nothing of it comes over the edge, on either side.
    for row in &after {
        assert!(red(row[31]) > 0.9 && (32..SIZE[0] as usize).all(|x| red(row[x]) < 0.0011), "{} beside {}", red(row[31]), red(row[32]));
    }
    // What is even stays as it is, to the bit.
    fill(&gpu, &lit, |_, _| light(0.75));
    fill(&gpu, &depth, |_, _| 0f32.to_bits());
    gpu.run(|list| fog::record(&gpu.device, list, &lit, &clear, &depth, |_| true).unwrap());
    assert!(texels(&gpu, &lit).iter().flatten().all(|w| *w == light(0.75)));
    clean(&gpu);
}
