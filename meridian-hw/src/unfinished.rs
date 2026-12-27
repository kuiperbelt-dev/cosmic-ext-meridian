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

fn file(data: &Path) -> PathBuf {
    data.join("unfinished.json")
}

/// The measurements and the profile of one display that wait here.
fn waiting(data: &Path, key: &str) -> PathBuf {
    data.join("unfinished").join(format!("{key}.icc"))
}

pub fn load(data: &Path) -> Option<Unfinished> {
    serde_json::from_slice(&fs::read(file(data)).ok()?).ok()
}

/// Stores the result in place of any earlier one. `built` holds each display's profile, with
/// its measurements beside it.
pub fn save(data: &Path, displays: Vec<Display>, built: &[PathBuf]) -> io::Result<()> {
    discard(data)?;
    fs::create_dir_all(data.join("unfinished"))?;
    for (display, profile) in displays.iter().zip(built) {
        let to = waiting(data, &display.key);
        for extension in ["ti3", "icc"] {
            fs::copy(profile.with_extension(extension), to.with_extension(extension))?;
            fs::File::open(to.with_extension(extension))?.sync_all()?;
        }
    }
    write(
        data,
        &Unfinished {
            displays,
            undone: false,
        },
    )
}

fn write(data: &Path, unfinished: &Unfinished) -> io::Result<()> {
    write_to_disk(&file(data), &serde_json::to_vec_pretty(unfinished)?)
}

pub fn set_undone(data: &Path, undone: bool) -> io::Result<()> {
    match load(data) {
        Some(unfinished) => write(data, &Unfinished { undone, ..unfinished }),
        None => Ok(()),
    }
}

/// Forgets the result.
pub fn discard(data: &Path) -> io::Result<()> {
    let gone = |r: io::Result<()>| match r {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    gone(fs::remove_file(file(data)))?;
    gone(fs::remove_dir_all(data.join("unfinished")))
}

/// Installs the profiles and adds the results to each display's history: all of them, or
/// after an error none.
pub(crate) fn install(data: &Path) -> Result<()> {
    let unfinished = load(data).context("the result is no longer there")?;
    let mut added = Vec::new();
    let done = install_all(data, &unfinished, &mut added);
    if done.is_err() {
        for file in added {
            let _ = fs::remove_file(file);
        }
    } else {
        discard(data)?;
    }
    done
}

fn install_all(data: &Path, unfinished: &Unfinished, added: &mut Vec<PathBuf>) -> Result<()> {
    for d in &unfinished.displays {
        let from = waiting(data, &d.key);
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
pub fn keep(rig: &mut dyn Rig, displays: &[DisplayPlan], dirs: &Dirs) -> Result<()> {
    let unfinished = load(&dirs.data).context("the result is no longer there")?;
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
    let result = set.and_then(|ending| install(&dirs.data).map(|()| ending));
    let never = AtomicBool::new(false);
    session::finish(result, rig, displays, &snapshots, &dirs.recovery, &never).map(|_| ())
}
