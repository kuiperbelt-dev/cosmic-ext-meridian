//! A calibration that is measured and not yet kept. Its records and profiles are on disk
//! before the user is asked, so closing the window loses none of them.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, bail};
use meridian_core::ddc::PanelState;
use serde::{Deserialize, Serialize};

use crate::recovery::write_to_disk;
use crate::session::{self, Dirs, DisplayPlan, Ending, Rig, restore_leftovers};
use crate::setup::{self, Setup, States};
use crate::store::{self, Record};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Display {
    pub key: String,
    pub name: String,
    pub record: Record,
    /// How the monitor was set when this was measured, where it can tell.
    pub state: Option<PanelState>,
    /// Meridian set this monitor, and it did not answer when asked how it stands.
    #[serde(default)]
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unfinished {
    pub displays: Vec<Display>,
    /// The user answered Undo, and may still take that back.
    pub undone: bool,
}

impl Unfinished {
    /// Names the result by its displays: one waits for each set of them.
    pub fn id(&self) -> String {
        id(self.displays.iter().map(|d| d.key.as_str()))
    }
}

/// The name of the result for these displays.
pub fn id<'a>(keys: impl Iterator<Item = &'a str>) -> String {
    let mut keys: Vec<&str> = keys.collect();
    keys.sort_unstable();
    keys.join("+")
}

/// Holds every waiting result, each in a folder named for it.
fn root(data: &Path) -> PathBuf {
    data.join("unfinished")
}

fn file(data: &Path, id: &str) -> PathBuf {
    root(data).join(id).join("result.json")
}

/// The measurements and the profile of one display that wait here.
fn waiting(data: &Path, id: &str, key: &str) -> PathBuf {
    root(data).join(id).join(format!("{key}.icc"))
}

pub fn load(data: &Path, id: &str) -> Option<Unfinished> {
    serde_json::from_slice(&fs::read(file(data, id)).ok()?).ok()
}

/// Every result that waits, the newest first.
pub fn all(data: &Path) -> Vec<Unfinished> {
    let folders = fs::read_dir(root(data)).into_iter().flatten().flatten();
    let mut all: Vec<Unfinished> = folders.filter_map(|f| load(data, f.file_name().to_str()?)).collect();
    let newest = |u: &Unfinished| u.displays.iter().map(|d| d.record.taken_at).max();
    all.sort_by_key(|u| std::cmp::Reverse(newest(u)));
    all
}

/// Stores the result and returns its name. It replaces those whose displays it all covers.
/// `built` holds each display's profile, with its measurements beside it.
pub fn save(data: &Path, displays: Vec<Display>, built: &[PathBuf]) -> io::Result<String> {
    let result = Unfinished {
        displays,
        undone: false,
    };
    let id = result.id();
    for old in all(data) {
        let covered = |d: &Display| result.displays.iter().any(|new| new.key == d.key);
        if old.displays.iter().all(covered) {
            discard(data, &old.id())?;
        }
    }
    fs::create_dir_all(root(data).join(&id))?;
    for (display, profile) in result.displays.iter().zip(built) {
        let to = waiting(data, &id, &display.key);
        for extension in ["ti3", "icc"] {
            fs::copy(profile.with_extension(extension), to.with_extension(extension))?;
            fs::File::open(to.with_extension(extension))?.sync_all()?;
        }
    }
    write(data, &result)?;
    Ok(id)
}

fn write(data: &Path, unfinished: &Unfinished) -> io::Result<()> {
    write_to_disk(&file(data, &unfinished.id()), &serde_json::to_vec_pretty(unfinished)?)
}

pub fn set_undone(data: &Path, id: &str, undone: bool) -> io::Result<()> {
    match load(data, id) {
        Some(unfinished) => write(data, &Unfinished { undone, ..unfinished }),
        None => Ok(()),
    }
}

/// Forgets a result.
pub fn discard(data: &Path, id: &str) -> io::Result<()> {
    match fs::remove_dir_all(root(data).join(id)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Installs the profiles and adds the results to each display's history: all of them, or
/// after an error none.
pub(crate) fn install(data: &Path, id: &str) -> Result<()> {
    let unfinished = load(data, id).context("the result is no longer there")?;
    let mut added = Vec::new();
    let done = install_all(data, &unfinished, &mut added);
    if done.is_err() {
        for file in added {
            let _ = fs::remove_file(file);
        }
    } else {
        discard(data, id)?;
    }
    done
}

fn install_all(data: &Path, unfinished: &Unfinished, added: &mut Vec<PathBuf>) -> Result<()> {
    for d in &unfinished.displays {
        let from = waiting(data, &unfinished.id(), &d.key);
        let raw = data.join(&d.key).join(format!("{:012}.ti3", d.record.taken_at));
        copy(&from.with_extension("ti3"), &raw, added).context("could not store the measurements")?;
        copy(&from, &d.record.profile, added).context("could not install the profile")?;
    }
    for d in &unfinished.displays {
        added.push(store::add(data, &d.key, &d.record)?);
    }
    Ok(())
}

/// Copies a file so that the new name never holds part of it.
fn copy(from: &Path, to: &Path, added: &mut Vec<PathBuf>) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = to.with_extension("partial");
    added.push(partial.clone());
    fs::copy(from, &partial)?;
    fs::File::open(&partial)?.sync_all()?;
    fs::rename(&partial, to)?;
    added.push(to.to_path_buf());
    Ok(())
}

/// Keeps a result after its run has ended: sets the monitors as they were measured and
/// installs it. Refuses when that cannot be done for every display of the result. After an
/// error the monitors are as before and the result still waits.
pub fn keep(rig: &mut dyn Rig, displays: &[DisplayPlan], dirs: &Dirs, id: &str) -> Result<()> {
    let unfinished = load(&dirs.data, id).context("the result is no longer there")?;
    for d in &unfinished.displays {
        if !displays.iter().any(|p| p.key == d.key) {
            bail!("Connect the {} first. The result includes it.", d.name);
        }
        if d.silent {
            bail!(
                "The {} did not answer when it was measured. Undo, then calibrate it again.",
                d.name
            );
        }
    }
    restore_leftovers(rig, displays, &dirs.recovery)?;
    let states: States = unfinished
        .displays
        .iter()
        .filter_map(|d| Some((d.key.clone(), d.state?)))
        .collect();
    let mut snapshots = Vec::new();
    let set = if states.is_empty() {
        Ok(Ending::Kept)
    } else {
        setup::set_all(
            &Setup::new("the result", states),
            rig,
            displays,
            &dirs.recovery,
            &mut snapshots,
        )
    };
    let result = set.and_then(|ending| install(&dirs.data, id).map(|()| ending));
    let never = AtomicBool::new(false);
    session::finish(result, rig, displays, &snapshots, &dirs.recovery, &never).map(|_| ())
}
