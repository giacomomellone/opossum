use std::{
    env, io,
    path::{Path, PathBuf},
};

pub(crate) fn find_sidecar(name: &str) -> io::Result<PathBuf> {
    let gui_executable = env::current_exe()?;
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    resolve_sidecar(&gui_executable, &filename, cfg!(debug_assertions))
}

fn resolve_sidecar(
    gui_executable: &Path,
    filename: &str,
    development: bool,
) -> io::Result<PathBuf> {
    let gui_directory = gui_executable
        .parent()
        .ok_or_else(|| io::Error::other("Could not locate the GUI executable directory"))?;

    let sibling = gui_directory.join(filename);
    if sibling.is_file() {
        return Ok(sibling);
    }

    // Dioxus nests the development executable below target/dx/opossum/debug, with
    // extra levels on macOS. Find that directory before looking in Cargo's debug output.
    if development
        && let Some(dx_debug_directory) = gui_directory
            .ancestors()
            .find(|directory| directory.ends_with("dx/opossum/debug"))
        && let Some(target_directory) = dx_debug_directory.ancestors().nth(3)
    {
        let cargo_binary = target_directory.join("debug").join(filename);
        if cargo_binary.is_file() {
            return Ok(cargo_binary);
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "Could not find {filename} at {} or {}. Run just build to build the sidecars.",
                sibling.display(),
                cargo_binary.display()
            ),
        ));
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("Could not find {filename} at {}", sibling.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_cargo_sidecars_for_dioxus_development_layouts() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("custom target");
        let debug = target.join("debug");
        fs::create_dir_all(&debug).unwrap();

        for (gui_path, filename) in [
            ("macos/Opossum.app/Contents/MacOS/opossum", "opossum_cli"),
            ("linux/app/opossum", "opossum_cli"),
            ("windows/app/opossum.exe", "opossum_cli.exe"),
        ] {
            let cargo_binary = debug.join(filename);
            fs::write(&cargo_binary, []).unwrap();
            let gui = target.join("dx/opossum/debug").join(gui_path);
            assert_eq!(resolve_sidecar(&gui, filename, true).unwrap(), cargo_binary);
            assert_eq!(
                resolve_sidecar(&gui, filename, false).unwrap_err().kind(),
                io::ErrorKind::NotFound,
            );
        }
    }

    #[test]
    fn packaged_gui_uses_the_sidecars_beside_executable() {
        let temp = tempfile::tempdir().unwrap();
        for (directory, gui_name, suffix) in [
            ("Opossum.app/Contents/MacOS", "opossum", ""),
            ("usr/bin", "opossum", ""),
            ("Program Files/Opossum", "opossum.exe", ".exe"),
        ] {
            let executable_directory = temp.path().join(directory);
            fs::create_dir_all(&executable_directory).unwrap();
            let gui = executable_directory.join(gui_name);
            for name in ["opossum_cli", "opossum_backend"] {
                let filename = format!("{name}{suffix}");
                let binary = executable_directory.join(&filename);
                fs::write(&binary, []).unwrap();
                assert_eq!(resolve_sidecar(&gui, &filename, false).unwrap(), binary);
            }
        }
    }
}
