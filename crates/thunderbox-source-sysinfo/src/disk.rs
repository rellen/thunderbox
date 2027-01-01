//! The steps of the file system that the keeper of the samples takes.
//!
//! Each step goes through the trait [`Disk`]. The program uses [`SystemDisk`]. A
//! test uses a disk in memory, which can stop at each step, return an error, or
//! lose the bytes that no sync covered. ADR 0232 in `docs/contributor/adr`
//! records the reason.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use thunderbox_core::Timestamp;

/// What the system states about a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct About {
    /// `true` for a regular file, or for a link to one.
    pub is_file: bool,
    /// The count of the bytes.
    pub length: u64,
    /// The moment of the last change of the file or of its name.
    pub changed: Timestamp,
}

/// A file that is open for a write.
pub trait DiskFile: Write {
    /// Waits until the bytes of the file reach the disk.
    ///
    /// # Errors
    ///
    /// This method returns an error when the system returns one.
    fn sync(&mut self) -> io::Result<()>;
}

/// The steps of a file system. Each method returns the error that the system
/// returns.
pub trait Disk {
    /// The type of an open file.
    type File: DiskFile;

    /// Returns what the system states about a path, or `None` for no file.
    fn about(&self, path: &Path) -> io::Result<Option<About>>;

    /// Returns `true` when nothing has this name. A link to no file has the
    /// name.
    fn is_free(&self, path: &Path) -> io::Result<bool>;

    /// Reads the first bytes of a file, and not more than `limit` of them.
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>>;

    /// Opens an empty file with the mode 0600. It removes the bytes of a file
    /// that exists.
    fn create(&self, path: &Path) -> io::Result<Self::File>;

    /// Opens a file for a write at its end, and makes it with the mode 0600 when
    /// it does not exist.
    fn append(&self, path: &Path) -> io::Result<Self::File>;

    /// Cuts a file to its first `length` bytes.
    fn cut(&self, path: &Path, length: u64) -> io::Result<()>;

    /// Gives a file another name, and replaces the file of that name.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Deletes a file.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Returns each name of a folder.
    fn names(&self, folder: &Path) -> io::Result<Vec<OsString>>;

    /// Waits until the names of a folder reach the disk.
    fn sync_folder(&self, folder: &Path) -> io::Result<()>;
}

/// The file system of the machine.
#[derive(Debug, Clone, Copy)]
pub struct SystemDisk;

impl DiskFile for File {
    fn sync(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

impl Disk for SystemDisk {
    type File = File;

    fn about(&self, path: &Path) -> io::Result<Option<About>> {
        match fs::metadata(path) {
            Ok(about) => Ok(Some(About {
                is_file: about.is_file(),
                length: about.len(),
                changed: about.ctime().saturating_mul(1000),
            })),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn is_free(&self, path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
            Err(error) => Err(error),
        }
    }

    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let file = File::open(path)?;
        let length = file.metadata()?.len().min(limit);
        let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
        file.take(limit).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn create(&self, path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
    }

    fn append(&self, path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)
    }

    fn cut(&self, path: &Path, length: u64) -> io::Result<()> {
        OpenOptions::new().write(true).open(path)?.set_len(length)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn names(&self, folder: &Path) -> io::Result<Vec<OsString>> {
        fs::read_dir(folder)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect()
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }
}
