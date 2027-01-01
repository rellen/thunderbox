//! A disk in memory, which the tests of the keeper use.
//!
//! The disk can stop a program at each step, or return an error there, also after
//! a part of the bytes of a write. It also knows which bytes and which names a
//! sync covered, so a stop of the power can lose the others.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use thunderbox_core::Timestamp;

use crate::disk::{About, Disk, DiskFile};

/// The content of one file.
#[derive(Debug, Clone, Default)]
struct Content {
    /// The bytes that a read returns.
    bytes: Vec<u8>,
    /// The bytes of the last sync.
    synced: Vec<u8>,
    /// The moment of the last change of the name.
    changed: Timestamp,
}

/// A change of a name that no sync of the folder covered yet.
#[derive(Debug, Clone)]
enum Change {
    Made(PathBuf, usize),
    Renamed(PathBuf, PathBuf, usize),
    Removed(PathBuf),
}

#[derive(Debug, Default)]
struct State {
    contents: Vec<Content>,
    names: BTreeMap<PathBuf, usize>,
    synced_names: BTreeMap<PathBuf, usize>,
    changes: Vec<Change>,
}

/// The disk of one machine. Each program has a [`MemoryDisk`] on it.
#[derive(Debug, Clone, Default)]
pub struct Machine {
    state: Rc<RefCell<State>>,
    pub now: Rc<Cell<Timestamp>>,
}

/// What happens at the chosen step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The step returns an error, and the program continues.
    Error,
    /// The program stops before the end of the step.
    Stop,
}

/// The step of a program that does not end.
#[derive(Debug, Clone, Copy)]
pub struct Plan {
    /// The count of the steps before it.
    pub after: u32,
    pub kind: Kind,
    /// The part of the bytes that a write still writes, in parts of 255.
    pub part: u8,
}

impl Machine {
    /// Returns the files of a program that starts now.
    pub fn program(&self) -> MemoryDisk {
        MemoryDisk {
            machine: self.clone(),
            plan: Rc::default(),
            met: Rc::default(),
            is_dead: Rc::default(),
            watch: Watch::default(),
        }
    }

    /// Returns the bytes of a file.
    pub fn get(&self, path: &Path) -> Option<Vec<u8>> {
        let state = self.state.borrow();
        let index = state.names.get(path)?;
        Some(state.contents[*index].bytes.clone())
    }

    /// Writes a file that is safe on the disk, as another program does.
    pub fn put(&self, path: &Path, bytes: &[u8]) {
        let mut state = self.state.borrow_mut();
        let index = state.contents.len();
        state.contents.push(Content {
            bytes: bytes.to_vec(),
            synced: bytes.to_vec(),
            changed: self.now.get(),
        });
        state.names.insert(path.to_path_buf(), index);
        state.synced_names.insert(path.to_path_buf(), index);
    }

    /// Deletes a file, as a person does.
    pub fn delete(&self, path: &Path) {
        let mut state = self.state.borrow_mut();
        state.names.remove(path);
        state.synced_names.remove(path);
        state.changes.retain(|change| match change {
            Change::Made(to, _) | Change::Renamed(_, to, _) => to != path,
            Change::Removed(_) => true,
        });
    }

    /// Returns the path of each file, in order.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.state.borrow().names.keys().cloned().collect()
    }

    /// Stops the power.
    ///
    /// Each change of a name since the last sync of the folder can be lost by
    /// itself. A file keeps the bytes of its last sync, and a part of the later
    /// ones. `seed` chooses.
    pub fn stop_the_power(&self, mut seed: u64) {
        let mut next = |count: u64| {
            // The numbers of a simple generator are good enough for this choice.
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % count
        };
        let mut state = self.state.borrow_mut();
        let mut names = state.synced_names.clone();
        for change in std::mem::take(&mut state.changes) {
            if next(2) == 0 {
                continue;
            }
            match change {
                Change::Made(path, index) => {
                    names.insert(path, index);
                }
                Change::Renamed(from, to, index) => {
                    names.remove(&from);
                    names.insert(to, index);
                }
                Change::Removed(path) => {
                    names.remove(&path);
                }
            }
        }
        for content in &mut state.contents {
            if content.bytes != content.synced {
                let pairs = content.bytes.iter().zip(&content.synced);
                let common = pairs.take_while(|(a, b)| a == b).count();
                let more = content.bytes.len() - common;
                let part = usize::try_from(next(more as u64 + 2)).unwrap();
                content.bytes = if part > more {
                    content.synced.clone()
                } else {
                    content.bytes[..common + part].to_vec()
                };
                content.synced = content.bytes.clone();
            }
        }
        state.synced_names = names.clone();
        state.names = names;
    }
}

/// The disk as one program sees it.
#[derive(Debug, Clone)]
pub struct MemoryDisk {
    machine: Machine,
    plan: Rc<Cell<Option<Plan>>>,
    met: Rc<Cell<bool>>,
    is_dead: Rc<Cell<bool>>,
    watch: Watch,
}

/// A function that a test runs at each step.
type EachStep = Box<dyn FnMut()>;

/// The function of a disk, when a test gave one.
#[derive(Clone, Default)]
struct Watch(Rc<RefCell<Option<EachStep>>>);

impl std::fmt::Debug for Watch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Watch")
    }
}

impl MemoryDisk {
    /// Runs `watch` at each step from now on.
    pub fn watch(&self, watch: impl FnMut() + 'static) {
        *self.watch.0.borrow_mut() = Some(Box::new(watch));
    }

    /// Chooses the step that does not end.
    pub fn plan(&self, plan: Option<Plan>) {
        self.met.set(false);
        self.plan.set(plan);
    }

    /// Returns `true` when the program reached the chosen step, and forgets the
    /// plan.
    pub fn met_the_plan(&self) -> bool {
        self.plan.set(None);
        self.met.get()
    }

    /// Returns `true` after the program stopped at the chosen step.
    pub fn is_dead(&self) -> bool {
        self.is_dead.get()
    }

    /// Counts one step. It returns the part of a write that still happens when the
    /// step does not end.
    fn step(&self) -> Result<(), u8> {
        if let Some(watch) = self.watch.0.borrow_mut().as_mut() {
            watch();
        }
        if self.is_dead.get() {
            return Err(0);
        }
        match self.plan.get() {
            Some(plan) if plan.after == 0 => {
                self.plan.set(None);
                self.met.set(true);
                self.is_dead.set(plan.kind == Kind::Stop);
                Err(plan.part)
            }
            Some(plan) => {
                self.plan.set(Some(Plan {
                    after: plan.after - 1,
                    ..plan
                }));
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Counts one step that happens in whole or not at all.
    fn whole_step(&self) -> io::Result<()> {
        self.step()
            .map_err(|_| io::Error::other("The test stops this step."))
    }

    /// Returns the index of the content of a file.
    fn find(&self, path: &Path) -> io::Result<usize> {
        let state = self.machine.state.borrow();
        let found = state.names.get(path).copied();
        found.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    /// Opens the file of this name, and makes it when it does not exist.
    fn open(&self, path: &Path) -> MemoryFile {
        let index = self.find(path).unwrap_or_else(|_| {
            let mut state = self.machine.state.borrow_mut();
            let index = state.contents.len();
            state.contents.push(Content {
                changed: self.machine.now.get(),
                ..Content::default()
            });
            state.names.insert(path.to_path_buf(), index);
            state.changes.push(Change::Made(path.to_path_buf(), index));
            index
        });
        MemoryFile {
            disk: self.clone(),
            index,
        }
    }
}

/// An open file of a [`MemoryDisk`].
#[derive(Debug)]
pub struct MemoryFile {
    disk: MemoryDisk,
    index: usize,
}

impl MemoryFile {
    fn change<T>(&self, change: impl FnOnce(&mut Content) -> T) -> T {
        change(&mut self.disk.machine.state.borrow_mut().contents[self.index])
    }
}

impl Write for MemoryFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let was_dead = self.disk.is_dead();
        match self.disk.step() {
            Ok(()) => {
                self.change(|content| content.bytes.extend_from_slice(bytes));
                Ok(bytes.len())
            }
            Err(part) => {
                let count = bytes.len() * usize::from(part) / 255;
                if !was_dead {
                    self.change(|content| content.bytes.extend_from_slice(&bytes[..count]));
                }
                Err(io::Error::other("The test stops this write."))
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl DiskFile for MemoryFile {
    fn sync(&mut self) -> io::Result<()> {
        self.disk.whole_step()?;
        self.change(|content| content.synced = content.bytes.clone());
        Ok(())
    }
}

impl Disk for MemoryDisk {
    type File = MemoryFile;

    fn about(&self, path: &Path) -> io::Result<Option<About>> {
        self.whole_step()?;
        let state = self.machine.state.borrow();
        Ok(state.names.get(path).map(|index| About {
            is_file: true,
            length: state.contents[*index].bytes.len() as u64,
            changed: state.contents[*index].changed,
        }))
    }

    fn is_free(&self, path: &Path) -> io::Result<bool> {
        self.whole_step()?;
        Ok(self.find(path).is_err())
    }

    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        self.whole_step()?;
        let mut bytes = self.machine.state.borrow().contents[self.find(path)?]
            .bytes
            .clone();
        bytes.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(bytes)
    }

    fn create(&self, path: &Path) -> io::Result<MemoryFile> {
        self.whole_step()?;
        let file = self.open(path);
        file.change(|content| content.bytes.clear());
        Ok(file)
    }

    fn append(&self, path: &Path) -> io::Result<MemoryFile> {
        self.whole_step()?;
        Ok(self.open(path))
    }

    fn cut(&self, path: &Path, length: u64) -> io::Result<()> {
        self.whole_step()?;
        let index = self.find(path)?;
        let mut state = self.machine.state.borrow_mut();
        state.contents[index]
            .bytes
            .truncate(usize::try_from(length).unwrap());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.whole_step()?;
        let index = self.find(from)?;
        let mut state = self.machine.state.borrow_mut();
        state.contents[index].changed = self.machine.now.get();
        state.names.remove(from);
        state.names.insert(to.to_path_buf(), index);
        let change = Change::Renamed(from.to_path_buf(), to.to_path_buf(), index);
        state.changes.push(change);
        Ok(())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.whole_step()?;
        self.find(path)?;
        let mut state = self.machine.state.borrow_mut();
        state.names.remove(path);
        state.changes.push(Change::Removed(path.to_path_buf()));
        Ok(())
    }

    fn names(&self, folder: &Path) -> io::Result<Vec<OsString>> {
        self.whole_step()?;
        let state = self.machine.state.borrow();
        let inside = state
            .names
            .keys()
            .filter(|path| path.parent() == Some(folder));
        Ok(inside
            .filter_map(|path| path.file_name())
            .map(OsString::from)
            .collect())
    }

    fn sync_folder(&self, _: &Path) -> io::Result<()> {
        self.whole_step()?;
        let mut state = self.machine.state.borrow_mut();
        state.changes.clear();
        state.synced_names = state.names.clone();
        Ok(())
    }
}
