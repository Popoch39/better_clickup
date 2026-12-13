//! Puts a downloaded package in place of the running app. The new version runs from the next
//! launch: the app restarts into it when asked, or the next time it is opened.
//!
//! Blocking file work: it runs off the UI thread, on a blocking thread of the tokio runtime.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow, bail};
use flate2::read::GzDecoder;

use super::package::PackageKind;

/// The executable in the folder of a Linux package.
const EXECUTABLE_NAME: &str = "better-clickup";
/// The app in the archive of the macOS package.
const APP_BUNDLE_NAME: &str = "Better ClickUp.app";
/// Where the new version is laid out beside the installed one, on the same file system so that
/// putting it in place is a rename.
const STAGING_NAME: &str = ".better-clickup-update";

/// Installs `package`, of `kind`, over the running app. Answers what to start to run the new
/// version: the executable, or the app bundle on macOS.
pub fn install(package: &[u8], kind: PackageKind) -> anyhow::Result<PathBuf> {
    let executable = std::env::current_exe().context("cannot find the running executable")?;
    match kind {
        PackageKind::ExecutableArchive => {
            let staged = executable.with_file_name(STAGING_NAME);
            extract_executable(package, &staged)?;
            replace_running_executable(&staged)?;
            Ok(executable)
        }
        PackageKind::Executable => {
            let staged = executable.with_file_name(STAGING_NAME);
            fs::write(&staged, package).context("cannot write the new executable")?;
            replace_running_executable(&staged)?;
            Ok(executable)
        }
        PackageKind::AppBundleArchive => {
            let bundle = app_bundle_of(&executable)
                .ok_or_else(|| anyhow!("the app does not run from Better ClickUp.app"))?;
            install_app_bundle(package, &bundle)?;
            Ok(bundle)
        }
    }
}

/// Puts the executable at `staged` in place of the running one, then removes `staged`.
fn replace_running_executable(staged: &Path) -> anyhow::Result<()> {
    let replaced = self_replace::self_replace(staged).context("cannot replace the executable");
    remove_file_if_any(staged);
    replaced
}

/// Writes the executable of a Linux package to `destination`, executable.
fn extract_executable(package: &[u8], destination: &Path) -> anyhow::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(package));
    for entry in archive.entries().context("cannot read the package")? {
        let mut entry = entry.context("cannot read the package")?;
        if !is_package_executable(&entry.path().context("cannot read the package")?) {
            continue;
        }
        remove_file_if_any(destination);
        entry
            .unpack(destination)
            .context("cannot write the new executable")?;
        make_executable(destination)?;
        return Ok(());
    }
    bail!("the package holds no executable")
}

/// Whether `path`, in a Linux package, is its executable: `<folder>/better-clickup`.
fn is_package_executable(path: &Path) -> bool {
    let mut components = path.components();
    let (Some(_folder), Some(file), None) =
        (components.next(), components.next(), components.next())
    else {
        return false;
    };
    file.as_os_str() == EXECUTABLE_NAME
}

#[cfg(unix)]
fn make_executable(path: &Path) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .context("cannot make the new executable executable")
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> anyhow::Result<()> {
    Ok(())
}

/// The `.app` bundle `executable` runs from: `<bundle>/Contents/MacOS/<executable>`.
fn app_bundle_of(executable: &Path) -> Option<PathBuf> {
    let bundle = executable.parent()?.parent()?.parent()?;
    let is_bundle = bundle
        .extension()
        .is_some_and(|extension| extension == "app");
    is_bundle.then(|| bundle.to_path_buf())
}

/// Unpacks the macOS package beside `bundle`, then swaps the new app in for it.
fn install_app_bundle(package: &[u8], bundle: &Path) -> anyhow::Result<()> {
    let staging = bundle.with_file_name(STAGING_NAME);
    remove_dir_if_any(&staging);
    let unpacked = tar::Archive::new(GzDecoder::new(package))
        .unpack(&staging)
        .context("cannot unpack the package");
    let swapped = unpacked.and_then(|()| swap_bundle(bundle, &staging.join(APP_BUNDLE_NAME)));
    remove_dir_if_any(&staging);
    swapped
}

/// Puts the bundle at `new` in place of `bundle`. The bundle in place stays whole if that
/// fails: it is moved aside first, and moved back when the new one cannot take its place.
fn swap_bundle(bundle: &Path, new: &Path) -> anyhow::Result<()> {
    if !new.is_dir() {
        bail!("the package holds no {APP_BUNDLE_NAME}");
    }
    let aside = bundle.with_file_name(format!(".{APP_BUNDLE_NAME}.old"));
    remove_dir_if_any(&aside);
    fs::rename(bundle, &aside).context("cannot move the installed app aside")?;
    if let Err(error) = fs::rename(new, bundle) {
        if let Err(restore) = fs::rename(&aside, bundle) {
            eprintln!("Could not put the installed app back: {restore}");
        }
        return Err(error).context("cannot put the new app in place");
    }
    // The running app still reads its own files through the handles it holds.
    remove_dir_if_any(&aside);
    Ok(())
}

/// Removes the file at `path`, which is fine not to exist. Anything else is only logged: what
/// is left is a leftover, not a failure of the update.
fn remove_file_if_any(path: &Path) {
    log_removal(path, fs::remove_file(path));
}

/// Removes the folder at `path` and what it holds, as [`remove_file_if_any`] does a file.
fn remove_dir_if_any(path: &Path) {
    log_removal(path, fs::remove_dir_all(path));
}

fn log_removal(path: &Path, removal: io::Result<()>) {
    match removal {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            eprintln!("Could not remove {}: {error}", path.display());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    /// A `.tar.gz` holding each `(path, content)` of `files`.
    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, content) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, path, *content)
                .expect("the file is archived");
        }
        builder
            .into_inner()
            .and_then(GzEncoder::finish)
            .expect("the archive is written")
    }

    /// An empty folder of its own for a test, under the temporary folder.
    fn scratch_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let dir = std::env::temp_dir().join(format!("better-clickup-{name}-{nanos}"));
        fs::create_dir_all(&dir).expect("the folder is created");
        dir
    }

    #[test]
    fn extracts_the_executable_of_a_linux_package() {
        let package = archive(&[
            ("better-clickup-0.3.0-x/install.sh", b"#!/bin/sh"),
            ("better-clickup-0.3.0-x/better-clickup", b"new executable"),
        ]);
        let dir = scratch_dir("extract");
        let destination = dir.join("staged");

        extract_executable(&package, &destination).expect("the executable is extracted");

        assert_eq!(
            fs::read(&destination).ok(),
            Some(b"new executable".to_vec())
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_package_without_executable_fails() {
        let package = archive(&[("better-clickup-0.3.0-x/install.sh", b"#!/bin/sh")]);
        let dir = scratch_dir("no-executable");

        assert!(extract_executable(&package, &dir.join("staged")).is_err());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn finds_the_bundle_an_executable_runs_from() {
        let executable =
            Path::new("/Applications/Better ClickUp.app/Contents/MacOS/better-clickup");

        assert_eq!(
            app_bundle_of(executable),
            Some(PathBuf::from("/Applications/Better ClickUp.app"))
        );
    }

    #[test]
    fn an_executable_outside_a_bundle_has_none() {
        assert_eq!(
            app_bundle_of(Path::new("/usr/local/bin/better-clickup")),
            None
        );
    }

    #[test]
    fn installs_the_app_of_a_macos_package_in_place_of_the_old_one() {
        let dir = scratch_dir("bundle");
        let bundle = dir.join(APP_BUNDLE_NAME);
        fs::create_dir_all(bundle.join("Contents")).expect("the old app is laid out");
        fs::write(bundle.join("Contents/Info.plist"), "old").expect("the old app is laid out");
        let package = archive(&[("Better ClickUp.app/Contents/Info.plist", b"new")]);

        install_app_bundle(&package, &bundle).expect("the app is installed");

        assert_eq!(
            fs::read_to_string(bundle.join("Contents/Info.plist")).ok(),
            Some("new".to_owned())
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_macos_package_without_app_leaves_the_old_one() {
        let dir = scratch_dir("bundle-missing");
        let bundle = dir.join(APP_BUNDLE_NAME);
        fs::create_dir_all(bundle.join("Contents")).expect("the old app is laid out");
        fs::write(bundle.join("Contents/Info.plist"), "old").expect("the old app is laid out");
        let package = archive(&[("Other.app/Contents/Info.plist", b"new")]);

        assert!(install_app_bundle(&package, &bundle).is_err());
        assert_eq!(
            fs::read_to_string(bundle.join("Contents/Info.plist")).ok(),
            Some("old".to_owned())
        );
        fs::remove_dir_all(dir).ok();
    }
}
