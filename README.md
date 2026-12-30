<p align="center">
  <img src="docs/assets/vcrr-logo.webp" alt="VCRR" width="420">
</p>

<h1 align="center">VCRR</h1>

<p align="center"><b>Velocity Core Render Runtime</b><br>
An Xbox Series title running natively on Windows, from your own copy. Built for speed.</p>

<p align="center">
  <a href="#where-it-stands">Status</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#what-vcrr-adds">What VCRR adds</a> ·
  <a href="#fast-self-diagnosis">Problems</a> ·
  <a href="#building-from-source">Build</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="#support-vcrr">Support</a> ·
  <a href="#license">License</a> ·
  <a href="#shoutouts">Shoutouts</a>
</p>

<p align="center">
  <a href="https://ko-fi.com/sh4rron"><img src="https://img.shields.io/badge/Support%20VCRR-Ko--fi-FF5E5B?logo=ko-fi&logoColor=white" alt="Support VCRR on Ko-fi"></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="License: GPL-3.0-or-later"></a>
</p>

---

VCRR runs the Xbox Series version of the game on a Windows PC. The console's CPU is x86-64
like a PC's, so the game's own code is loaded and run natively; the console's system software
is reimplemented, and its graphics programs are translated for the PC's graphics card. You load
a save and play in the open world.

VCRR is a performance runtime: its goal is a **stable 30+ fps on mid-range NVIDIA laptops, with
no loss of picture quality**, and every change that claims speed comes with measured before and
after numbers.

> [!IMPORTANT]
> This repository **does not contain the game, keys or an executable of the game**, and it does
> not explain how to get them. You need your own copy, with its files already readable on disk.
> Nothing here decrypts or works around any protection, and nothing goes online. Everything VCRR
> creates (translated shaders, caches and your saves) comes from your game and stays on your PC.
> VCRR is not affiliated with or endorsed by the game's developer or publisher.

## Where it stands

**v0.7.0: VCRR Native dual-engine runtime, Packed Pairs 16-bit + live-autotuned shader pipeline, and fresh LLVM PGO + Fat-LTO.** On an RTX 4060 Laptop (8 GB) with the PS5 Pro preset (Series X, Ray Reconstruction Force On, zero graphics nerfed):
- **1440p DLSS Performance (FG Off, 60s sustained):** **38.3 fps** (37.1 to 39.2 fps sustained, up from 28.7 fps in v0.6.1, P99 34.4 ms, VRAM 5.92 to 5.93 GB with zero creep)
- **1440p DLSS Performance (2x DLSS FG):** **31.1 base fps (63.0 FG)**, P99 42.2 ms, VRAM 6.12 GB
- **1440p DLSS Quality (2x DLSS FG):** **22.1 base fps (45.0 FG)** (up from 19.0 base fps in v0.6.1, +16.0%, VRAM 6.52 GB)
- **1080p DLSS Performance (FG Off / 2x FG):** **40.4 to 47.1 fps** (P99 28.6 to 31.7 ms, VRAM 5.55 GB) / **37.2 to 39.1 base fps (75 to 79 FG)**

Highlights across v0.4.0 to v0.7.3:

- **Fresh-install shader catalog, GTX (Low-End) preset & banner fixes (v0.7.2-v0.7.3):** bundled the compressed 93k+ pipeline catalog (`bin\render.pipelines.zlib`, 1.08 MB) and fixed first-launch / post-cache-clear precompile skipping so `Medium` (~7,350 essential compute + city shaders) and `Full` (~106,000 pipelines) work from day one; fixed the top `Compiling pipelines` banner so it only appears on real uncached compiles and hides cleanly after 1.5 s; added the `GTX (Low-End)` launcher preset (FSR 3.1 + VRS, RT/heavy shadows off, clean medium textures/cars/water, auto-recommended on GTX cards) and fixed the Home Shader compile toggle persistence.

- **VCRR Native dual-engine runtime (v0.7.0):** built directly into the VCRR Launcher (`Engine: Native / Classic`) with automatic GPU detection, ReBAR `GPU_UPLOAD` + cross-attempt VRAM frame-arena matching, Streamline DLSS + Ray Reconstruction, 2x/3x/4x XeSS Frame Generation, automatic monitor resolution fitting (never silently defaulting sub-4K displays to 4K), unified NVIDIA 2 GB shader heap setup (`vcrr.exe` + `vcrr-game.exe`), and shared saves/settings.
- **Packed Pairs 16-bit + live-autotuned GPU shader pipeline (v0.7.0):** 13,800+ DXIL-validated packed mesh-to-pixel shader pairs plus 10 live-measured open-world shader profiles (including `CS_Tree_BatchCull` at -71% GPU time and the heaviest mesh+pixel draw pair at -20%, verified 4/4 ABBA rounds and 0 DXIL validator errors) with zero visual loss.
- **Fresh multi-scenario LLVM PGO + Fat-LTO + single-CGU AVX2 (v0.7.0):** 118B-sample PGO profile trained live across 1440p, 2x DLSS FG, and 1080p scenes, paired with Fat-LTO, `codegen-units = 1`, and `x86-64-v3` codegen for higher average FPS and tighter P99 frametimes.
- **Original Left-Docked F10 Command Deck, Signature F9 HUD, and Live Shader Compile Card (v0.7.0):** brand-new 100% original left-docked vertical-rail F10 Command Deck (leaving the center of the screen completely clear while tuning settings live, with 6 tabs including `RT & Fixes` for Night & Sun Shadow Fix, Experimental RT Q2+/Q3, RT Ultra Denoiser, and Smooth Fog Filter), VCRR's baby-blue `#89CFF0` F9 HUD (`1x` compact pill with native FPS, FG FPS, and ms; `2x` full telemetry card), and an animated top-center pipeline compiling card that stays informative during both startup and live first-run shader compiles at zero idle FPS cost.
- **3-Tier Shader Compile Picker & Isolated Driver Cache (v0.7.0):** choose `Fast` (instant launch, compiles while playing with a first-run notice), `Medium` (recommended default: pre-compiles ~7,200 essential compute and city shaders in ~1-3 minutes), or `Full` (pre-compiles all 100,000+ pipelines upfront for a stutter-free experience) directly on the Launcher Home screen. Every verified `places.bin` cache now isolates its NVIDIA `DXCache` namespace automatically to prevent cross-run bloom edge wrap-around and sampler-shifted flicker.
- **Faster shaders and frames (v0.6.0):** the heaviest programs read their data in fewer steps, the recording threads take their work in a better order, and streaming on 8 GB cards goes round in circles far less when you stand or walk in the city.
- **A much shorter first start (v0.6.0):** about 10,000 pipelines are made before you play instead of about 99,000. The rest is made in the background.
- **Ray Reconstruction on or off as its own pick (v0.6.0):** a row on the Launcher's Home page, with the measured cost in fps beside it.
- **Ray Reconstruction rebuilt (v0.5.0):** the game's own reflection filters are switched off and Ray Reconstruction gets a real reflection ray for every pixel, with guides for water, glass, motion and hit distance.
- **VRAM creep & heap reclamation overhaul (v0.5.0):** upgraded texture allocation to 5 size-segregated D3D12MA pools (tiny 4 KiB, medium, large, xlarge, RT/DS), enabled texture-heap compaction for all GPUs under 20 GB (including 12 GB and 16 GB cards), extended the WDDM spill guard to 4-16 GB GPUs with proactive trimming before WDDM spills or Streamline `out of VRAM` (code 39) warnings, and immediately release the idle DLSS SR instance when Ray Reconstruction activates (~150-300 MB saved).
- **Upgraded DLSS Ray Reconstruction guide pipeline (v0.5.0):** added a dedicated compute guide pass (`VCRR_RR_GUIDES`, on by default) generating reprojected specular motion vectors (`GBuffer.SpecularMvec`), temporal disocclusion/normal/hit-distance responsivity masks (`DLSSD.ResponsivityMask`), and HDR emissive reactive masks for cleaner reflections and less ghosting.
- **AMD Radeon RX 6000 / 7000 (RDNA 2/3) stability & fixes (v0.4.2-v0.5.0):** fixed the in-world `0x887A0006` GPU page fault (live-verified on RX 6600), fixed black NaN lighting patches on roads, sidewalks, and vehicles, added a persistent per-driver SEH compiler fault skip-list (`faulted-pipelines.txt`) so faulting AMD shaders are never retried across runs, and added an opt-in tiled alias pool override (`VCRR_ALIAS_TILED`).
- **Full XeSS 3.0.2 FG + All-in-One Launcher Settings (v0.5.0):** bundled Intel XeSS 3.0.2 (`libxess.dll`, `libxess_fg.dll`, `libxell.dll`) with a direct `2x/3x/4x` XeSS Frame Generation toggle, added Distant Heat Haze (`VCRR_HEAT_HAZE`, zero shader rebuilds at default), DualSense Controller Speaker (`VCRR_DS_SPEAKER`), CPU Core Placement (`VCRR_CORES`), Ray Reconstruction Guides (`VCRR_RR_GUIDES`), and Custom Cache Folder (`VCRR_CACHE_DIR`) in Launcher Settings, and fixed preset switching after Crash Guard.
- **NVIDIA Streamline FG default, 2 GB shader heap, and HDR/DLC controls (v0.4.3):** fixed NVIDIA Frame Generation falling back to driver NGX (`0xbad00005` -> silent FSR FG flicker), raised the NVIDIA shader heap profile to 2048 MiB, raised PS5 Pro texture streaming and volumetrics to High on 12 GB+ GPUs (keeping 8 GB cards trimmed to ~6.2 GB), and added HDR output (`VCRR_HDR`) and Owned Store IDs (`VCRR_OWNED`) directly in Launcher Settings.
- **LLVM PGO + Fat LTO, dedicated submit-ahead GPU worker, and faster translated shaders (v0.4.0):**
  ~4% smaller DXIL overall (up to 12% fewer instructions in the heaviest shaders), non-blocking
  Reflex pacing by default, 0.2 ms median frame-to-frame delta, and 0.0 ms pipeline compile waits.
- **RTX 40 MFG 3x & 4x, FSR 3.1 FG (2x), and Reflex 2 Frame Warp (experimental):** RTX 40 3x/4x
  live-verified on RTX 4060 Laptop with `Streamline+` (`slproxy`) fixed, FSR 3.1 2x unlocked for
  non-RTX-40 cards, and 1-click Reflex 2 download in the launcher.
- **PS5 Pro preset & 8 GB VRAM overhaul:** 1440p Series X with higher visual settings (playable
  even on 8 GB VRAM), 1,024-shard texture layout cache, 4000 MB streaming floor, 0.5 s
  pressure-aware sparse tile unmap, and zero-copy DirectStorage mip streaming.
- **Launcher overhaul with live Community chat & system tray notifications:** real-time channels
  (`#general`, `#help`, `#bugs`, `#showcase`), threads, GitHub login, image/log uploads, GIF
  picker, minimize-to-tray with native Windows reply/@mention notifications, live Depth of Field
  toggle in F10, Before you play Home card, Borderless/Windowed & Unlimited FPS cap, ~8 MB RAM
  idle (0 MB WebView2 in-game), mod-DLL crash protection, and 1-click in-place auto-update.

Earlier, v0.3.0 introduced VCRR's own 9-language launcher, live F10 frame-rate caps, ultrawide/16:10
support, Intel XeSS frame generation, and Crash Guard; v0.2.1 ended audio stutter, moved autosaves
off the game's thread, and evened out frame pacing.

Measured by the maintainer on an **RTX 4060 Laptop (8 GB) with a Ryzen 7 8845HS**, Series S
profile at 1920x1080 (with v0.4.0 also measured on Series X at 1440p). The fps is frames the game
renders (generated frames not counted):

| Build | Average fps | Slowest 10% of 5-s windows | 99th percentile frame |
|---|---|---|---|
| VCRR before v0.1.0 (stream budget 2500 MB) | 21.4 to 24.1 | 18.8 to 22.8 fps | 54 to 87 ms |
| VCRR v0.1.0 (stream budget picked for the card, 3300 MB), laptop in Hybrid GPU mode | 25.7 | 24.6 fps | 47 ms |
| VCRR v0.1.0, laptop set to dGPU mode | 26.2 | 24.8 fps | 46.5 ms |
| **VCRR v0.2.0: deferred translation** | **28.5 to 29.0** | **26.6 fps** | **42 to 43 ms** |
| VCRR v0.2.0, DLSS Quality, no frame generation | 28.7 | 27.1 fps | 43.4 ms |
| VCRR v0.2.0, DLSS Quality, no frame generation, `VCRR_REFLEX_SLEEP=0` | **29.3** | **26.9 fps** | **36.9 ms** |
| **VCRR v0.2.1**, DLSS Quality, no frame generation | **28.8 to 29.3** | **27.0 to 27.3 fps** | **42.6 to 44.8 ms** |
| **VCRR v0.3.0**, DLSS Quality, no frame generation | **30 fps++** | not measured yet | not measured yet |
| **VCRR v0.4.0** (LLVM PGO + submit-ahead), Series X 1440p, DLSS Quality, no frame generation | **35 fps++** | 0.2 ms frame-to-frame delta | -8.5 to -9.0 ms vs baseline |
| **VCRR v0.5.0**, PS5 Pro preset at 1440p, Ray Reconstruction (Performance), no frame generation | **27.9fps to 29.9fps** | not measured yet | not measured yet |
| **VCRR v0.6.0**, PS5 Pro preset at 1440p, Ray Reconstruction (Performance), driving through the city, no frame generation (v0.5.1 on the same drive: 22.9 to 23.0) | **25.3 to 26.6** | not measured yet | 52 to 55 ms |
| **VCRR v0.6.0**, the same drive with DLSS Performance and no Ray Reconstruction (v0.5.1: 26.9 to 28.6) | **30.2 to 31.9** | not measured yet | 43 to 50 ms |
| **VCRR v0.7.0 Native** (Packed Pairs + LLVM PGO + Fat-LTO), PS5 Pro 1440p, DLSS Performance + Ray Reconstruction, no frame generation | **35.8 to 40.3** | 33 to 38 fps | **33.1 to 38.2 ms** |
| **VCRR v0.7.0 Native**, PS5 Pro 1080p, DLSS Performance + Ray Reconstruction, no frame generation (2x DLSS FG: 39.1 base / 79 FG) | **47.1** | 44+ fps | **28.6 ms** |

Run-to-run noise is about 1 fps. Every row ran with the monitor on a laptop port wired to the
integrated GPU, so each frame was copied across to it, even with the laptop set to dGPU mode; on
a port wired to the RTX card it may be a little faster (not measured yet). The rows without a
setting named used DLSS Balanced with 2x frame generation; DLSS Quality without frame generation
is about as fast here and gives a sharper picture. Deferred translation is on by default from
v0.2.0 (`VCRR_DEFER=0` turns it off).

Deferred translation moves the recording of the game's graphics work off the game's own threads
onto replay threads. Cutting the work still left on the game's threads seven-fold did not change
the frame rate, so recording is no longer what holds the frame back. The card's queues are now
occupied about 99% of the time, and earlier card timings showed much of that is waiting rather
than drawing (about 16 ms of real work in a 42 ms frame). That is what VCRR works on next.

## What you need

- **Windows 10 or 11, 64-bit**, and your own copy of the game, unpacked.
- **A graphics card with 8 GB of video memory or more.** VCRR is tuned on an NVIDIA RTX 4060
  Laptop; AMD Radeon RX 6000/7000 (RDNA 2/3) is live-verified on RX 6600, and Intel Arc cards are
  supported with unit-tested RT guards.
- **16 GB of RAM runs it:** players report it playable, and VCRR uses about 10 GB in the city.
  32 GB leaves room for everything else. On 16 GB keep Windows' page file on, on an SSD.

## Quick start

1. **Download and extract the VCRR package** from [Releases](https://github.com/sh4rron/vcrr/releases)
   (`vcrr-vX.Y.Z-windows-nvidia-FULL.zip`: the `VCRR\` folder with `configure.cmd`,
   `series-s.cmd`, `series-x.cmd` and `bin\vcrr.exe`).
2. **Run `series-s.cmd`** (8 GB cards) or `series-x.cmd`. The first launch asks for your
   unpacked game folder and the output size, and on NVIDIA sets the driver's shader heap for
   `vcrr.exe` (Windows asks for administrator rights once). DLSS, Streamline and FSR come in the
   package: nothing to download.
3. **If the shader heap was not set** (you said no, or the game ends with `0x887A0005` a few
   minutes in), set it by hand from an Administrator PowerShell in that folder:
   ```powershell
   .\bin\vcrr.exe nv-profile --mb 2048
   ```
   **Coming from another build?** The driver's profile belongs to an executable by its
   name, so one made for another exe does not cover `vcrr.exe`. `.\bin\vcrr.exe nv-profile` (no
   admin needed) shows what is set.
4. **Laptops:** in **Windows Settings > System > Display > Graphics**, add `VCRR\bin\vcrr.exe`
   and set it to **High performance**.
5. **On the first launch, wait** for the shader counter at the top of the window to reach
   100 %: input is held until then. `series-s.cmd` suits 8 to 12 GB of video memory,
   `series-x.cmd` 16 GB and more.

Coming from an older VCRR? Settings, saves and the shader cache carry over, and settings
exported by older VCRR builds still import.

## What VCRR adds

- **Fast build:** whole-program optimization (fat LTO, one code unit) for x86-64-v3 processors:
  +8 % fps and far fewer hitches, measured.
- **Recording threads placed and prioritized** for the processor's cores, so the game's render
  phases are not starved.
- **A new performance panel (F9):** a minimal glass capsule with the frame rate, frame
  generation, frame time and 1 % low.
- **Button prompts that follow your hands:** Xbox pad, PlayStation pad, or keyboard and mouse,
  switched by whatever you used last.
- **Profiling built in:** fine Tracy zones down to each part of a draw's setup, for anyone who
  wants to find the next millisecond.

## Fast self-diagnosis

| Symptom | Fix |
|---|---|
| **`exit -2005270523`** (`0x887A0005` after the loading screen) | On NVIDIA run `.\bin\vcrr.exe nv-profile --mb 2048` (or `1024`) from an Administrator PowerShell. On 8–12 GB cards use `series-s.cmd` and leave `stream_budget = default` in `options.ini` (about 3300 MB on 8 GB cards; under 2500 starves streaming). |
| **`exit -1073740791`** (`WaterTarget: no host copy`) | Wrong graphics card or out of video memory: set `vcrr.exe` to **High performance** in Windows' graphics settings, use `series-s.cmd`, and set `stream_budget = 2000`. |
| **`Error: no replacement shaders`** | `vcrr.exe` was started outside the package: keep it in `Vcrr\bin\` beside `shader-replace\`, `dlss\` and `fsr\`, and start it with `series-s.cmd` / `series-x.cmd`. |
| **No input at the start** | Wait for the shader counter to finish. For a DualSense, close Steam and DS4Windows. |

To report a problem, make a log archive (check it for personal information first):

```powershell
.\bin\vcrr.exe zip-logs
```

## Documentation

| Guide | What it covers |
|---|---|
| [Setup and quick start](docs/setup-and-quickstart.md) | Folder layout, `nv-profile`, video memory presets, laptops, saves, frame generation |
| [Troubleshooting and crashes](docs/troubleshooting-and-crashes.md) | Exit codes and what fixes them |
| [Controls and input](docs/controls-and-input.md) | Mouse and keyboard, DualSense, `controls.ini`, mods |
| [FAQ](docs/faq.md) | Memory, ray tracing, resolutions, building |
| [Commands and variables](docs/environment-variables.md) | Every `vcrr.exe` command and `VCRR_*` switch |

## Building from source

Requirements: Windows 10/11 x64, Rust (`stable`), Visual Studio 2022 C++ Build Tools and the
Windows SDK (`dxc.exe`).

```powershell
cargo test --workspace
# The fast build VCRR ships (several minutes longer to build):
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --profile fast -p vcrr
# Then copy target\fast\vcrr.exe into your Vcrr\bin\ folder.
```

`cargo build --release -p vcrr` makes a plain build in `target\release\`. The DLSS, FSR and
Agility SDK files are redistributables that are not in this repository; they come with the
package. See [CONTRIBUTING.md](CONTRIBUTING.md) for the rules on changes.

## Support VCRR

VCRR is free and always will be. It is made by one person in their spare time, and every fix,
release and log read costs real hours and the tools behind them. If VCRR runs well for you and
you want to keep the updates coming, a tip helps a lot:

<p align="center">
  <a href="https://ko-fi.com/sh4rron"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support VCRR on Ko-fi"></a>
</p>

Not able to tip? Sending a `logs\play.log` with your GPU when something goes wrong, or telling a
friend, helps just as much.

## License

VCRR is free software under the **GNU General Public License, version 3 or later**. See
[LICENSE](LICENSE). Its source, including every change made to the projects it builds on, is
here. Forks, repacks, or derivative builds that incorporate VCRR code or launcher/runtime changes
must preserve this notice and attribute **VCRR by sh4rron** (`https://github.com/sh4rron/vcrr`) in
their `README` and license notices in accordance with GPL-3.0 Section 7(b).

---

## Shoutouts

VCRR stands on the work of these projects and the people behind them. Thank you.

- **CNF's original `larp`** (`GPL-3.0-or-later`): the compatibility layer everything here started from.
- **[LarpCity](https://github.com/larpcity/larp)** and its contributors (`GPL-3.0-or-later`): the direct source base of VCRR.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors (`GPL-3.0-or-later`).
- **[Darner](https://github.com/tyr0nsur/Darner)** and contributors (`GPL-3.0-or-later`): DualSense, button prompts, `nv-profile`, HDR10, guards against three crashes of the title, and more.
- **[VODKA](https://github.com/skuza-oss/vodka)** by skuza and contributors (`GPL-3.0-or-later`): a fellow fork whose performance work showed the way.
- **BEER** (`GPL-3.0-or-later`): newer shader optimiser passes and shadow rules (its own and those of the projects it credits), Ray Reconstruction guide pipeline research, size-segregated texture pool ideas, and heat-haze shader stripping reference.
- **SFL-Larp** by skodar (`GPL-3.0`): Streamline frame generation pacing insights.
- **CoinTosser** by skodar (`GPL-3.0`): when a multiply needs its zero test, and which sums stay unfused.
- **Nightlight Fix** by crsN (`GPL-3.0-or-later`): lit rooms behind windows and further reaching globe lamps at night.
- **[XCL](https://github.com/ivall/xcl)** by ivall and contributors (`GPL-2.0-only`): a behavioural reference.
- The forks and testers of the community: `larp-amd`, `VIda-LARP`, `larp-amd-linux`, gamingwithhomie's `larp`, and everyone who sent captures, logs, benchmarks, and fixes upstream and in the VCRR Community chat.
- **Open-source Rust & C ecosystems and SDKs:** [Tauri](https://tauri.app), [mimalloc](https://github.com/microsoft/mimalloc), [libdeflate](https://github.com/ebiggers/libdeflate), [iced-x86](https://github.com/icedland/iced), [blake3](https://github.com/BLAKE3-team/BLAKE3), [Tracy](https://github.com/wolfpld/tracy), [DirectX 12 Agility SDK](https://devblogs.microsoft.com/directx/directx12agility/), [NVIDIA Streamline & DLSS SDK](https://github.com/NVIDIA-RTX/Streamline), [AMD FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK), and [Intel XeSS SDK](https://github.com/intel/xess).
