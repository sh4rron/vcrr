//! The nine-value mean of the two shadow denoise programs against the programs themselves. Skipped unless
//! `VCRR_TEST_SHADOW_MEAN` names a folder with their containers, taken from the player's own game files.
//! `VCRR_TEST_SHADOW_MEAN_OUT` names a folder that gets the DXIL, to read with `dxc -dumpbin`.
//! The switches are read once a process: the caller sets them, and runs the test once each way.

#[test]
fn the_two_denoisers_translate_and_pass_the_validator() {
    let Some(dir) = std::env::var_os("VCRR_TEST_SHADOW_MEAN") else {
        eprintln!("skipping the shadow mean: VCRR_TEST_SHADOW_MEAN unset");
        return;
    };
    // As on the common host: an NVIDIA card with waves of 32 lanes.
    vcrr_shader::emit::set_host_nvidia_windows(true);
    vcrr_shader::emit::set_host_max_wave(32);
    use vcrr_shader::emit::validator::Validator;
    let mut validator = Validator::load(Validator::default_path().as_deref()).unwrap();
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let container = std::fs::read(&path).unwrap();
        let mut host = vcrr_shader::emit::translate(&container).unwrap();
        validator.validate(&mut host.dxil).unwrap();
        if let Some(out) = std::env::var_os("VCRR_TEST_SHADOW_MEAN_OUT") {
            let name = if path.to_string_lossy().contains("Packed") { "packed" } else { "plain" };
            std::fs::write(std::path::Path::new(&out).join(format!("{name}.dxil")), &host.dxil).unwrap();
        }
        seen += 1;
    }
    assert_eq!(seen, 2);
}
