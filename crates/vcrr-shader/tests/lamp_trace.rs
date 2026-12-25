//! The lamps' traced shadow programs take a split dispatch's part (`USER_GROUP_BASE`), so `vcrr-gpu`'s
//! `indirect.rs` may run more than 65,535 groups of them in parts. Skipped unless `VCRR_TEST_LAMP_TRACE` names a
//! folder with their containers, taken from the player's own game files.

#[test]
fn every_lamp_trace_program_reads_the_part_it_is_run_as() {
    let Some(dir) = std::env::var_os("VCRR_TEST_LAMP_TRACE") else {
        eprintln!("skipping the lamp trace programs: VCRR_TEST_LAMP_TRACE unset");
        return;
    };
    use vcrr_shader::emit::{USER_GROUP_BASE, sites};
    use vcrr_shader::native::RootType;
    sites::set_host_rt(true, true, true);
    vcrr_shader::emit::set_host_nvidia_windows(true);
    vcrr_shader::emit::set_host_max_wave(32);
    let mut failed = Vec::new();
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match vcrr_shader::emit::translate(&std::fs::read(&path).unwrap()) {
            Ok(host) => {
                let split = host.user_data.iter().any(|u| u.root == RootType::Other(USER_GROUP_BASE));
                eprintln!("{name}: reads the part {split}");
                seen += 1;
                if !split && !name.contains("ScreenSpaceOnly") {
                    failed.push(name);
                }
            }
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    assert!(seen >= 7, "{seen}");
}
