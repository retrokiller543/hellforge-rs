//! A zip of a built mod, which players drop into their `mods` folder.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::build::Built;

pub fn pack(built: &Built) -> Result<PathBuf> {
    let path = built.folder.with_file_name(format!("{}-{}.zip", built.package, built.version));
    let mut zip = ZipWriter::new(File::create(&path).with_context(|| path.display().to_string())?);
    add_folder(&mut zip, &built.folder, &built.package)?;
    zip.finish()?;
    Ok(path)
}

/// Adds the folder's files in the order of their names, without their times. Friends compare the zip's files, not the zip, but
/// the same build is then the same zip.
fn add_folder(zip: &mut ZipWriter<File>, folder: &Path, name: &str) -> Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{name}/{}", entry.file_name().to_str().context("a file's name is not Unicode")?);
        if entry.file_type()?.is_dir() {
            add_folder(zip, &entry.path(), &name)?;
        } else {
            zip.start_file(name, SimpleFileOptions::default())?;
            io::copy(&mut File::open(entry.path())?, zip)?;
        }
    }
    Ok(())
}
