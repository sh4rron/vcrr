//! Integration test for the left-docked VCRR F10 Command Deck via the real `overlay::show` / `overlay::lay` / `overlay::menu_hit` path.
use vcrr_overlay::overlay::{self, Band, MenuHit, Panel, Row, Span, Tone};

fn span(column: u16, text: &str, tone: Tone) -> Span {
    Span { column, text: text.to_owned(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn sample_rt_fixes_panel() -> Panel {
    Panel {
        columns: 76,
        rows: vec![
            row(
                Band::Title,
                vec![
                    span(1, "Settings", Tone::Heading),
                    span(12, " Display ", Tone::Dim),
                    span(22, "[RT & Fixes]", Tone::Value),
                    span(35, " HDR & FX ", Tone::Dim),
                    span(46, " Quality ", Tone::Dim),
                    span(56, " Controls ", Tone::Dim),
                    span(67, " System ", Tone::Dim),
                ],
            ),
            row(
                Band::Plain,
                vec![
                    span(1, "Limiter:", Tone::Dim),
                    span(10, "GPU (96% busy) - enable Frame Gen or lower DLSS mode", Tone::Value),
                ],
            ),
            row(
                Band::Plain,
                vec![
                    span(1, "Shadow fixes, ray tracing, denoiser, rain, fog, and DLSS 5.", Tone::Dim),
                    span(66, "3/24", Tone::Dim),
                ],
            ),
            row(Band::Rule, vec![]),
            row(Band::Plain, vec![span(2, "Night & Sun Shadow Fix", Tone::Text), span(34, "on", Tone::Value), span(60, "next start", Tone::Later)]),
            row(Band::Plain, vec![span(2, "Experimental RT (Q2+/Q3)", Tone::Text), span(34, "default (off)", Tone::Value), span(60, "next start", Tone::Later)]),
            row(Band::Selected, vec![span(2, "RT Ultra Denoiser", Tone::Heading), span(34, "< crisp >", Tone::Value), span(60, "next start", Tone::Later)]),
            row(Band::Plain, vec![span(2, "Rain Fix override (F10)", Tone::Text), span(34, "on", Tone::Value), span(60, "now", Tone::Now)]),
            row(Band::Plain, vec![span(2, "Smooth Fog Filter", Tone::Text), span(34, "on", Tone::Value), span(60, "now", Tone::Now)]),
            row(Band::Plain, vec![span(2, "Ray Reconstruction", Tone::Text), span(34, "force on", Tone::Value), span(60, "now", Tone::Now)]),
            row(Band::Plain, vec![span(2, "RR Preset", Tone::Text), span(34, "default (auto)", Tone::Value), span(60, "now", Tone::Now)]),
            row(Band::Plain, vec![span(2, "Max Ray Tracing", Tone::Text), span(34, "default (off)", Tone::Value), span(60, "off", Tone::Dim)]),
            row(Band::Plain, vec![span(2, "Path Tracing", Tone::Text), span(34, "Off", Tone::Value), span(60, "now, resets", Tone::Now)]),
            row(
                Band::Slider { selected: false, start: 34, end: 57, mark: 41_000 },
                vec![
                    span(2, "First-person FOV", Tone::Text),
                    span(21, "96 deg", Tone::Value),
                    span(60, "[Reset]", Tone::Text),
                    span(70, "now", Tone::Now),
                ],
            ),
            row(Band::Plain, vec![span(2, "Standalone RTAO", Tone::Text), span(34, "Off", Tone::Value), span(60, "now, resets", Tone::Now)]),
            row(Band::Plain, vec![span(2, "Full-detail reflections", Tone::Text), span(34, "default (off)", Tone::Value), span(60, "next start", Tone::Later)]),
            row(Band::Plain, vec![span(2, "Reflection quality", Tone::Text), span(34, "ultra", Tone::Fixed), span(60, "environment", Tone::Fixed)]),
            row(Band::Plain, vec![span(2, "Sharper textures", Tone::Text), span(34, "off", Tone::Value), span(60, "now", Tone::Now)]),
            row(Band::Rule, vec![]),
            row(Band::Plain, vec![span(1, "Ray-traced reflection and GI denoiser tuning preset (auto, crisp, max, raw, or off).", Tone::Text)]),
            row(Band::Plain, vec![span(1, "", Tone::Text)]),
            row(Band::Plain, vec![span(1, "Takes effect at the next start (RT denoiser globals are applied at startup).", Tone::Later)]),
            row(Band::Plain, vec![span(1, "", Tone::Later)]),
            row(Band::Plain, vec![span(1, "Active: DLSS 4.0 Super Resolution (Preset K) + Ray Reconstruction.", Tone::Value)]),
            row(Band::Rule, vec![]),
            row(Band::Plain, vec![span(1, "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide", Tone::Dim)]),
        ],
    }
}

#[test]
fn f10_command_deck_docks_left_and_hits_vertical_tabs() {
    let mut facts = vcrr_overlay::Now::default();
    facts.drawn_for = Some([1280, 720, 2560, 1440]);
    facts.output = Some((2560, 1440));
    facts.upscaler = vcrr_overlay::DLSS;
    facts.model = Some("K".into());
    facts.ray_reconstruction = true;
    facts.generated_each = 1;
    facts.generator = Some("DLSS");
    facts.memory = Some([[7_301_444_403, 6_442_450_944], [0, 0]]);
    vcrr_overlay::tell(facts);
    vcrr_overlay::frame(100);
    vcrr_overlay::second(Some(94.0));

    let panel = sample_rt_fixes_panel();
    overlay::show(panel);
    let laid = overlay::lay([1920, 1080]);
    assert_eq!(laid.len(), 1);
    let deck = &laid[0];

    // Left-docked, leaving center & right of the 1920x1080 screen unobstructed.
    assert!(deck.at[0] <= 40, "expected left-docked origin_x <= 40, got {}", deck.at[0]);
    assert!(
        deck.at[0] + deck.image.size[0] <= 800,
        "command deck must leave center & right open (right edge = {})",
        deck.at[0] + deck.image.size[0]
    );

    // Hit-test vertical tab 0 (Display) and tab 5 (System) inside the left rail.
    let rail_cx = (deck.at[0] as f32 + 16.0 + 72.0) / 1920.0;
    let tab0_y = (deck.at[1] as f32 + 16.0 + 68.0 + 12.0 + 19.0) / 1080.0;
    assert_eq!(overlay::menu_hit((1920, 1080), [rail_cx, tab0_y]), Some(MenuHit::Tab(0)));

    let tab5_y = (deck.at[1] as f32 + 16.0 + 68.0 + 12.0 + 5.0 * 43.0 + 19.0) / 1080.0;
    assert_eq!(overlay::menu_hit((1920, 1080), [rail_cx, tab5_y]), Some(MenuHit::Tab(5)));

    // Optional raw RGBA dump for visual inspection.
    if let Ok(out_path) = std::env::var("VCRR_F10_PREVIEW_RAW") {
        let mut bytes = Vec::with_capacity(16 + deck.image.texels.len() * 4);
        bytes.extend_from_slice(&deck.at[0].to_le_bytes());
        bytes.extend_from_slice(&deck.at[1].to_le_bytes());
        bytes.extend_from_slice(&deck.image.size[0].to_le_bytes());
        bytes.extend_from_slice(&deck.image.size[1].to_le_bytes());
        for &px in &deck.image.texels {
            bytes.extend_from_slice(&px.to_le_bytes());
        }
        std::fs::write(&out_path, bytes).expect("write raw preview");
    }

    overlay::hide();
}
