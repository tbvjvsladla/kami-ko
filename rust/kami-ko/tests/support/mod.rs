mod root;

use std::path::PathBuf;

pub use root::root;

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
