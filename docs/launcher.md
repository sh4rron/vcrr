# VCRR Launcher

`apps/launcher` is VCRR's own Windows launcher: a small Tauri 2 app (Rust in `src/`, plain
HTML, CSS and JavaScript in `ui/`). It sits beside `series-s.cmd` and `series-x.cmd` in a VCRR
package and starts the game the same way `bin\launch.ps1` does. The `.cmd` files keep working
without it.

## What it does

- **First run:** picks the game folder (saved as `game_dir` in `options.ini`), checks the
  graphics libraries beside `vcrr.exe`, sets NVIDIA's shader heap, suggests settings for the PC,
  and prepares graphics.
- **Libraries:** warns clearly when `bin\dlss`, `bin\streamline` or `bin\fsr` are missing (a
  common result of third-party launchers that build from source) and fetches them with
  `bin\libraries.ps1`, the same pinned, hash-checked downloads the package uses. On an NVIDIA
  card, Play is refused while `bin\dlss` is missing unless the player chooses to go on.
- **Shader heap:** runs `vcrr.exe nv-profile --mb 1024` elevated, after explaining the Windows
  administrator prompt and what "The operation was canceled by the user" means if they say No.
- **Settings for this PC:** Low, Medium (Series S), High (Series X) or Ultra (PS5 Pro), and next to it
  the resolution, the DLSS or FSR mode and frame generation, each picked on its own. All four are
  filled in from the card, its video memory and the display (marked with a star), and every choice
  is open on every card. The same choices are on Home and in Settings. The resolution with the star is
  the main display's own, or the nearest size of its shape that the card runs, and follows the
  display when a laptop is docked or a monitor swapped.
- **Graphics preparation:** runs the game once with the existing `VCRR_PRELOAD=1`, shows
  progress from the log, and remembers which VCRR build, driver and cache it prepared for, so it
  asks again only after an update, a new driver or a cleared cache.
- **Checks:** game copy, GPU and video memory, driver age, RAM, page file, SSD or hard disk, free
  space, laptop charger and power plan, and which GPU the game really ran on.
- **Crash Guard:** classifies how the game ended (video memory, memory, device lost, shader
  heap, Windows version, DLSS, missing game, crash) and offers a fix, such as Safer mode
  (Series S profile and lighter textures).
- **Saves:** backs up each title's saves and `settings.ini` before every game and update, with
  restore.
- **Updates:** checks GitHub releases of `sh4rron/vcrr`, refuses any download without a SHA-256,
  keeps `options.ini`, `data`, `cache` and `logs`, and keeps the old version for rollback.
- **Bug report:** a zip of logs and settings with user names and folders scrubbed. Nothing is
  uploaded.
- **Languages:** English (the reference), Indonesian, Spanish, Brazilian Portuguese, German,
  French, Russian, Simplified Chinese and Japanese, in `ui/i18n/*.js`. Missing keys fall back to
  English; a test keeps every file in step with `en.js`.
- **Look:** dark by default, with Light and Auto in Settings.

It adds no new `VCRR_*` variable or `options.ini` key.

## Staying light

- No frontend framework, bundler, web fonts or images: plain HTML, CSS and JavaScript, the
  system font and inline SVG icons.
- Nothing animates while the window is idle, and there are no background blurs, so WebView2
  does not redraw. Spinners run only while something is in progress.
- WebView2 starts with software drawing (no GPU process work), one renderer, and no background
  networking, component updates or extensions. Its profile lives in `launcher-data\webview`,
  not in the user's AppData.
- **While the game runs the window is closed** and WebView2 exits; only the launcher's own
  small process stays to wait on the game, write `logs\play.log` and catch a crash. The window
  comes back when the game ends, with Crash Guard if it ended badly.

## Files it keeps

`launcher-data\` in the package folder: `settings.json` (language, theme, preset, console,
Safer mode), the preparation note, save backups, rollback copies and its own logs.
`logs\play.log` and `logs\prepare.log` hold the last game and preparation output.

## Building

```powershell
cargo build --profile launcher -p vcrr-launcher
```

The `launcher` profile (root `Cargo.toml`) optimizes for size: `opt-level = "s"`, fat LTO, one
code unit, `panic = "abort"`, stripped. Only the launcher uses it.

The build draws the window icon into `apps/launcher/icons/` (ignored by git). Copy
`target\launcher\vcrr-launcher.exe` next to `series-s.cmd`; it finds `bin\vcrr.exe` from there.
`--package <folder>` points it at another package folder.
