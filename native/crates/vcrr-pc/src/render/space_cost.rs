//! Times for people: what the engine's buffers cost the card and the processor, by where they lie (a measurement, not a test of anything). Which of
//! the ways is measured the environment says: nothing for memory both reach, and for a card without it `VCRR_PC_RENDER_GPU_UPLOAD=0 VCRR_CVV=0` with
//! `VCRR_PC_RENDER_SHARED=1` or `=bus`.
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;

use super::pipelines::tests::compiled;
use super::space::Space;
use super::testgpu::{Gpu, committed};

/// What the buffers are together.
const ALL: u64 = 1 << 30;
/// What the engine writes in a frame of driving through the city, and in how many pieces (logs of 2026-12).
const WRITTEN: u64 = 18 << 20;
const PIECES: u64 = 160;
const FRAMES: usize = 120;

fn middle(mut all: Vec<f64>) -> (f64, f64) {
    all.sort_by(f64::total_cmp);
    (all[all.len() / 2], all[all.len() * 95 / 100])
}

#[test]
#[ignore = "a measurement"]
fn what_buffers_of_the_engine_cost() {
    let Some(gpu) = Gpu::get() else { return };
    let d = &gpu.device;
    // Every thread reads 256 bytes: one after the other, or 16 at a time from all over (vertices, instances, constants).
    let code = |place: &str| {
        compiled(
            "cs_6_0",
            &format!(
                "ByteAddressBuffer b : register(t0); RWByteAddressBuffer o : register(u0); cbuffer C : register(b0) {{ uint seed; }}
                uint mix(uint x) {{ x ^= x >> 16; x *= 0x45d9f3bu; x ^= x >> 16; x *= 0x45d9f3bu; return x ^ x >> 16; }}
                [numthreads(64, 1, 1)] void main(uint3 g : SV_GroupID, uint t : SV_GroupIndex) {{
                    uint n = g.x * 64 + t; uint4 s = 0;
                    for (uint i = 0; i < 16; i++) s ^= b.Load4(({place}) & {});
                    if (all(s == 0x12345678)) o.Store4(0, s);
                }}",
                ALL - 16
            ),
        )
    };
    let (Some(ordered), Some(scattered)) = (code("(n * 16 + i) * 16 + seed * 4096"), code("mix(n * 16 + i + seed * 0x9e3779b9u) * 16")) else { return };
    let space = Space::new(d).expect("the space");
    let from = 8u64 << 30;
    space.hold(from, ALL).expect("held");
    let block: Vec<u8> = (0..16u32 << 20).flat_map(|i| i.wrapping_mul(0x9e37_79b9).to_le_bytes()).collect();
    // SAFETY: our own bytes, as many as there are.
    (0..ALL / block.len() as u64).for_each(|n| unsafe { space.write(from + n * block.len() as u64, block.as_ptr(), block.len() as u64) }.expect("written"));
    // SAFETY: plain creations and lists of our own, run to their end; the view lies in a window of the space with memory behind it.
    unsafe {
        let params = [(D3D12_ROOT_PARAMETER_TYPE_UAV, 0), (D3D12_ROOT_PARAMETER_TYPE_SRV, 0)].map(|(kind, r)| D3D12_ROOT_PARAMETER {
            ParameterType: kind,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: r, RegisterSpace: 0 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        });
        let seed = D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 1 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        };
        let params = [params[0], params[1], seed];
        let desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 3, pParameters: params.as_ptr(), ..Default::default() };
        let mut blob = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).unwrap();
        let blob = blob.unwrap();
        let root: ID3D12RootSignature = d.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize())).unwrap();
        let made = |code: &[u8]| -> ID3D12PipelineState {
            let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::ManuallyDrop::new(Some(root.clone())),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            let state = d.CreateComputePipelineState(&desc).unwrap();
            std::mem::ManuallyDrop::drop(&mut desc.pRootSignature);
            state
        };
        let states = [made(&ordered), made(&scattered)];
        let out = committed(d, D3D12_HEAP_TYPE_DEFAULT, 256, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        let (window, at) = space.place(from).expect("a window");
        let view = window.GetGPUVirtualAddress() + at;
        let mut queries: Option<ID3D12QueryHeap> = None;
        d.CreateQueryHeap(&D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 }, &mut queries).unwrap();
        let (queries, times) = (queries.unwrap(), committed(d, D3D12_HEAP_TYPE_DEFAULT, 16, D3D12_RESOURCE_FLAG_NONE));
        let rate = gpu.queue.GetTimestampFrequency().unwrap() as f64;
        let mut n = 0u32;
        // The card's milliseconds for so many MiB.
        let mut reads = |state: usize, mib: u32| {
            n += 1;
            gpu.run(|l| {
                l.SetComputeRootSignature(&root);
                l.SetPipelineState(&states[state]);
                l.SetComputeRootUnorderedAccessView(0, out.GetGPUVirtualAddress());
                l.SetComputeRootShaderResourceView(1, view);
                l.SetComputeRoot32BitConstant(2, n, 0);
                l.EndQuery(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 0);
                l.Dispatch(mib * 64, 1, 1);
                l.EndQuery(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 1);
                l.ResolveQueryData(&queries, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &times, 0);
            });
            let t: Vec<u64> = gpu.read_buffer(&times, 0, 16).chunks(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
            (t[1] - t[0]) as f64 / rate * 1e3
        };
        // (The card's clocks go up first.)
        let began = Instant::now();
        while began.elapsed().as_secs_f64() < 2.0 {
            reads(0, 256);
        }
        for (state, name) in [(0, "in order"), (1, "from all over")] {
            for mib in [16, 128] {
                let (half, most) = middle((0..FRAMES).map(|_| reads(state, mib)).collect());
                println!("  the card reads {mib:3} MiB {name:13}: {half:7.3} ms, 95 of 100 within {most:7.3} ms ({:6.1} GiB/s)", f64::from(mib) / 1024.0 / (half / 1e3));
            }
        }
        // A frame: the engine's writes, and the card reads behind them.
        let (mut wrote, mut whole, mut read) = (Vec::new(), Vec::new(), Vec::new());
        let piece = WRITTEN / PIECES;
        for f in 0..FRAMES as u64 {
            let began = Instant::now();
            for p in 0..PIECES {
                let to = (f * PIECES + p).wrapping_mul(0x9e37_79b9_7f4a_7c15) % (ALL - piece) / 16 * 16;
                space.write(from + to, block.as_ptr(), piece).expect("written");
            }
            wrote.push(began.elapsed().as_secs_f64() * 1e3);
            read.push(reads(1, 16));
            whole.push(began.elapsed().as_secs_f64() * 1e3);
        }
        for (name, all) in [("the processor's 160 writes with 18 MiB", wrote), ("the card's 16 MiB from all over behind them", read), ("both, as seen from here", whole)] {
            let (half, most) = middle(all);
            println!("  {name}: {half:7.3} ms, 95 of 100 within {most:7.3} ms");
        }
    }
    println!("  {}", space.mapper().line());
    assert_eq!(gpu.complaints(), Vec::<String>::new());
}
