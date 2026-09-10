use std::path::PathBuf;
#[allow(dead_code)]
pub fn root() -> PathBuf {
    if let Some(root) = std::env::var_os("KAMI_KO_ROOT") {
        return root.into();
    }
    std::env::current_exe()
        .expect("test executable")
        .ancestors()
        .find(|p| p.join("SKILL.md").is_file() && p.join("runtime/pyproject.toml").is_file())
        .expect("run tests in package target or set KAMI_KO_ROOT")
        .to_path_buf()
}
#[allow(dead_code)]
pub fn binary() -> PathBuf {
    std::env::current_exe()
        .expect("test executable")
        .parent()
        .expect("deps")
        .parent()
        .expect("profile")
        .join(if cfg!(windows) {
            "kami-ko.exe"
        } else {
            "kami-ko"
        })
}
