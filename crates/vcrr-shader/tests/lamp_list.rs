//! The lamp list of the tile sorter against the program itself (`VCRR_RT_LAMP_LIGHTS=64`). Skipped unless
//! `VCRR_TEST_LAMP_SORTER` names the program's container, taken from the player's own game files.
//! `VCRR_TEST_LAMP_SORTER_OUT` names a folder that gets the DXIL, to read with `dxc -dumpbin`.

#[test]
fn the_sorter_translates_with_the_word_on_and_off() {
    let Some(path) = std::env::var_os("VCRR_TEST_LAMP_SORTER") else {
        eprintln!("skipping the lamp list: VCRR_TEST_LAMP_SORTER unset");
        return;
    };
    let container = std::fs::read(path).unwrap();
    // As on the common host: an NVIDIA card with waves of 32 lanes, so two host waves make one console wave.
    vcrr_shader::emit::set_host_nvidia_windows(true);
    vcrr_shader::emit::set_host_max_wave(32);
    // The word is read once a process: the caller sets it, and runs the test once each way.
    let mut host = vcrr_shader::emit::translate(&container).unwrap();
    use vcrr_shader::emit::validator::Validator;
    let dll = Validator::default_path();
    Validator::load(dll.as_deref()).unwrap().validate(&mut host.dxil).unwrap();
    if let Some(dir) = std::env::var_os("VCRR_TEST_LAMP_SORTER_OUT") {
        let word = std::env::var("VCRR_RT_LAMP_LIGHTS").unwrap_or_else(|_| "16".into());
        std::fs::write(std::path::Path::new(&dir).join(format!("sorter-{word}.dxil")), &host.dxil).unwrap();
    }
    assert!(!host.dxil.is_empty());
}
