use crate::state::config_dir;
use std::path::PathBuf;

pub fn code_file_path(slug: &str) -> PathBuf {
    config_dir().join(format!("{slug}.js"))
}
