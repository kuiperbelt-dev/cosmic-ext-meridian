//! Meridian's window: pick a goal, press Calibrate, keep or undo the result.

#![cfg_attr(not(test), warn(clippy::print_stderr, clippy::print_stdout))]

#[macro_use]
mod fl;
#[macro_use]
#[path = "../../meridian-hw/src/say.rs"]
mod say;
mod about;
mod art;
mod cli;
#[cfg(debug_assertions)]
mod demo;
mod eye;
mod job;
mod keys;
mod picture;
mod results;
mod settings;
mod words;

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cosmic::app::{Core, Task};
use cosmic::cctk::wayland_client::protocol::wl_output::WlOutput;
use cosmic::dialog::file_chooser;
use cosmic::iced::event::{self, PlatformSpecific, wayland};
use cosmic::iced::futures::SinkExt as _;
use cosmic::iced::futures::channel::mpsc;
use cosmic::iced::keyboard::{self, Key, key::Named};
use cosmic::iced::widget::scrollable::{AbsoluteOffset, scroll_to};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::ContextDrawer;
use cosmic::widget::{self, settings as ui};
use cosmic::{ApplicationExt as _, Element, theme};
use meridian_core::adjust::{AdjustError, MeterError};
use meridian_core::argyll::spotread::Zeroing;
use meridian_core::goal::{Gamut, Goal, Target};
use meridian_hw::Plain;
use meridian_hw::monitor;
use meridian_hw::progress::Progress;
use meridian_hw::session::{self, Balance, Command, Dirs, DisplayPlan, Ending, Event, Plan, Step, Trouble};
use meridian_hw::setup::{self, Setup, States};
use meridian_hw::spotread::{self, MeterInfo};
use meridian_hw::store::{self, ByEye, Kind, Record};
use meridian_hw::unfinished::{self, Unfinished};
use meridian_hw::words as shared;

use eye::Compare;
use job::Job;
use results::Results;
use settings::{Settings, WHITES};

const APP_NAME: &str = "Meridian";
const WARM_UP: Duration = Duration::from_secs(15 * 60);
const METERS: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/main/docs/MANUAL.md#meters");

/// What is in the error for the user to read: its own sentence, or that the disk is full or closed to Meridian.
/// The log gets the kind of the system's error, without its text.
fn reason(e: &anyhow::Error) -> String {
    let io = e.chain().find_map(|c| c.downcast_ref::<std::io::Error>());
    cosmic_ext_log::error!("action-failed", "An action failed: {:?}", io.map(std::io::Error::kind));
    if let Some(Plain(text)) = e.downcast_ref() {
        let mut chars = text.chars();
        let first: String = chars.next().into_iter().flat_map(char::to_uppercase).collect();
        let end = if text.ends_with(['.', '!', '?']) { "" } else { "." };
        return format!("{first}{}{end}", chars.as_str());
    }
    io.map_or_else(String::new, disk)
}

fn disk(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull => shared::disk_full(),
        std::io::ErrorKind::PermissionDenied => fl!("disk-not-allowed"),
        _ => String::new(),
    }
}

/// `what` was not done, followed by the reason when there is one to give.
fn not_done(what: &str, why: &str) -> String {
    if why.is_empty() {
        what.into()
    } else {
        fl!("two-sentences", what = what, why = why)
    }
}

/// [`not_done`] for a file that could not be read or written.
fn not_saved(what: &str, e: &std::io::Error) -> String {
    cosmic_ext_log::error!("file-failed", "{what} {:?}", e.kind());
    not_done(what, &disk(e))
}

/// What to say about a run that stopped on an error.
fn failure(e: &anyhow::Error) -> String {
    let meter = e.is::<MeterError>() || matches!(e.downcast_ref(), Some(AdjustError::Meter(_)));
    if meter {
        cosmic_ext_log::error!("meter-failed", "The meter stopped answering");
        fl!("meter-stopped")
    } else {
        let why = reason(e);
        if why.is_empty() { fl!("run-stopped") } else { why }
    }
}

/// How long a meter that is plugged in may take before that is said.
const METER_PATIENCE: Duration = Duration::from_secs(20);
/// How long a deleted setup can be put back.
const UNDO_TIME: Duration = Duration::from_secs(15);
/// A standard button that cannot be pressed yet, with its text grayed as well: libcosmic dims
/// only the background of this kind.
fn grayed<M>(button: widget::button::TextButton<'_, M>) -> widget::button::TextButton<'_, M> {
    let style = |theme: &cosmic::Theme| {
        let mut style = widget::button::Catalog::disabled(theme, &cosmic::theme::Button::Standard);
        let gray = theme.cosmic().button.on_disabled.into();
        style.text_color = Some(gray);
        style.icon_color = Some(gray);
        style
    };
    button.class(cosmic::theme::Button::Custom {
        active: Box::new(move |_, theme| style(theme)),
        disabled: Box::new(style),
        hovered: Box::new(move |_, theme| style(theme)),
        pressed: Box::new(move |_, theme| style(theme)),
    })
}

/// Where the keyboard goes when a question is up: the button that deletes nothing.
static DIALOG_CANCEL: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("dialog-cancel"));

fn main() -> cosmic::iced::Result {
    let asked = cli::parse(std::env::args().skip(1));
    if matches!(asked, Ok(cli::Start::Window { .. })) {
        cosmic_ext_log::start("meridian", env!("CARGO_PKG_VERSION"));
    } else {
        cosmic_ext_log::start_quietly("meridian", env!("CARGO_PKG_VERSION"));
    }
    let flags = match asked {
        Ok(cli::Start::Window { demo }) => Flags { demo },
        Ok(cli::Start::Help) => {
            answer!("{}", cli::HELP.trim_end());
            return Ok(());
        }
        Ok(cli::Start::Version) => {
            answer!("meridian {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Err(said) => {
            say!("{said}");
            std::process::exit(2);
        }
    };
    let window = cosmic::app::Settings::default()
        .size(Size::new(660.0, 850.0))
        .size_limits(cosmic::iced::Limits::NONE.min_width(440.0).min_height(420.0));
    cosmic_ext_parts::motion::follow_preference();
    cosmic::app::run_single_instance::<App>(window, flags)
}

#[derive(Clone)]
struct Flags {
    /// Simulated displays and meter.
    demo: bool,
}

impl cosmic::app::CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;
}

#[derive(Debug, Clone)]
enum Message {
    Plugged(Plugged),
    Displays(Vec<DisplayPlan>),
    Meter(Result<Option<MeterInfo>, String>),
    Goal(usize),
    Matching(bool),
    AsSeen(bool),
    Expert,
    Help,
    /// Opens or closes the About drawer.
    About,
    Scrolled(AbsoluteOffset),
    PageShown,
    OpenLink(String),
    White(usize),
    Luminance(i32),
    DefaultTarget,
    Thorough(usize),
    MeterType(usize, usize),
    Calibrate(Option<usize>),
    /// Enter was pressed and nothing on the page took it.
    Enter,
    Check(usize),
    Results(usize),
    WarmedUp,
    Command(Command),
    Cancel,
    /// An output and its connector, or `None` when it is gone.
    Output(WlOutput, Option<String>),
    /// Opens the question of which display looks right.
    ByEye,
    Beside(usize),
    Eye(eye::Press),
    Tick,
    Recover,
    Recovered(Result<(), String>),
    KeepCurrent,
    ImportData,
    Imported(Option<Result<(), String>>),
    OpenFiles(usize),
    Dismiss,
    /// Closes a warning and stays on the page.
    CloseWarning,
    /// The window got the keyboard. The monitors may have been changed meanwhile.
    Focused,
    States(States),
    SetupName(String),
    SaveSetup,
    /// The settings to save under a name.
    SetupRead(String, States),
    UseSetup(usize),
    SetupUsed(Result<(), String>),
    /// Deletes a setup, asking first only for the one that cannot be put back.
    AskRemoveSetup(usize),
    /// The answer to the question about `removing`.
    RemoveSetup(bool),
    /// Puts back what was deleted.
    UndoRemove,
    /// The toast's close button.
    CloseToast,
    /// The time of the toast with this number is up.
    ToastExpired(u32),
    /// Shows a result again after Undo.
    BringBack,
    /// Puts the settings back and calibrates the displays of the result again.
    MeasureAgain,
    /// Opens the folder the profiles are installed in.
    ShowProfiles,
    CopyProfilePath(usize),
    /// Takes out the profile of one display of the result on screen.
    RemoveProfile(usize),
    /// Takes out every Meridian profile of the connected displays.
    RemoveProfiles,
    /// Puts removed profiles back.
    UndoProfiles,
    /// Calibrates what a check found drifted.
    CalibrateAgain,
    /// A result left from an earlier run was installed, or not.
    KeptLater(Result<(), String>),
    FocusDialog,
}

enum Page {
    Home,
    WarmUp(Plan),
    Running {
        display: usize,
        step: Step,
        progress: Option<Progress>,
    },
    Results(Results),
    /// Which display looks right?
    ChooseByEye,
    Comparing(Box<Compare>),
    /// Waiting for the session to finish after an answer or a cancel.
    Ending(String),
}

struct Found {
    plan: DisplayPlan,
    history: Vec<Record>,
    by_eye: Option<ByEye>,
}

/// What a toast tells, with its way back where there is one.
#[derive(Debug, Clone, PartialEq)]
enum Toast {
    /// Setups were deleted.
    Deleted(String),
    /// A calibration was answered with Undo. Names the stored result.
    Undone(String),
    /// A calibration was kept.
    Kept,
    ProfileRemoved,
}

struct App {
    core: Core,
    /// The setup the user is being asked about before it is deleted.
    removing: Option<String>,
    toast: Option<Toast>,
    /// Which toast is up, so an older one's timer is ignored.
    toast_number: u32,
    /// A result undone before the app started has been looked for.
    offered: bool,
    /// The name of the stored result that is on screen or was last answered.
    result: String,
    /// What to calibrate once the running job has put the settings back.
    again: Option<Option<usize>>,
    about: cosmic::widget::about::About,
    /// How far the page is scrolled.
    scrolled: AbsoluteOffset,
    demo: bool,
    dirs: Option<Dirs>,
    settings: Settings,
    settings_path: Option<PathBuf>,
    displays: Vec<Found>,
    looked: bool,
    meter: Option<MeterInfo>,
    meter_plugged: bool,
    /// Since when the meter has been plugged in.
    plugged_at: Instant,
    meter_error: Option<String>,
    left_changed: Vec<DisplayPlan>,
    recovering: bool,
    recovery_failed: bool,
    /// The outputs in use when displays were last looked up.
    outputs: Vec<(String, Vec<u8>)>,
    /// What is plugged in now.
    plugged: Plugged,
    wl_outputs: Vec<(WlOutput, String)>,
    /// How the monitors were set when last read.
    states: States,
    states_read: bool,
    /// They may be set differently by now.
    stale: bool,
    /// The connected displays were matched by eye in a way a calibration can follow.
    seen_alike: bool,
    setups: Vec<Setup>,
    setup_name: String,
    /// A setup is being read or put in place.
    switching: bool,
    /// When the meter was last asked for, and whether the answer is still to come.
    asked_for_meter: Option<(Instant, bool)>,
    /// When the warm-up page was opened.
    warm_since: Instant,
    expert: bool,
    help: bool,
    page: Page,
    job: Option<Job>,
    /// The displays of the running job, by the index its events use.
    working_on: Vec<DisplayPlan>,
    /// How long each display of the run takes.
    run_time: Duration,
    checking: bool,
    /// The user was asked to turn the controls of a monitor.
    by_hand: bool,
    notice: Option<String>,
    #[cfg(debug_assertions)]
    script: demo::Script,
}

/// The displays in use and whether a meter is there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plugged {
    outputs: Vec<(String, Vec<u8>)>,
    meter: bool,
}

impl Plugged {
    fn read() -> Self {
        Self {
            outputs: monitor::connected(),
            meter: spotread::meter_plugged_in(),
        }
    }
}

/// Tells what is plugged in at first and after every change. The window is only drawn again when it hears something.
fn watch_plugged() -> impl cosmic::iced::futures::Stream<Item = Message> {
    cosmic::iced::stream::channel(1, async move |mut out: mpsc::Sender<Message>| {
        let mut told = None;
        loop {
            if let Ok(plugged) = tokio::task::spawn_blocking(Plugged::read).await
                && told.as_ref() != Some(&plugged)
            {
                told = Some(plugged.clone());
                if out.send(Message::Plugged(plugged)).await.is_err() {
                    return;
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Adds a line to what the window warns about.
fn add_notice(notice: &mut Option<String>, line: &str) {
    match notice {
        Some(said) => {
            said.push('\n');
            said.push_str(line);
        }
        None => *notice = Some(line.into()),
    }
}

fn ask_for_meter() -> Task<Message> {
    cosmic::task::future(async {
        let found = tokio::task::spawn_blocking(spotread::connected_meter).await;
        Message::Meter(match found {
            Ok(Ok(meter)) => Ok(meter),
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Err(fl!("argyll-missing")),
            Ok(Err(e)) => Err(not_saved(&fl!("meter-not-looked-for"), &e)),
            Err(_) => {
                cosmic_ext_log::warning!("meter-look-failed", "Looking for the meter failed");
                Err(fl!("meter-not-looked-for"))
            }
        })
    })
}

impl App {
    fn simulated_meter() -> MeterInfo {
        let kind = |letter: &str, name: &str| spotread::DisplayType {
            letter: letter.into(),
            name: name.into(),
        };
        #[cfg(debug_assertions)]
        let name = demo::meter_name();
        #[cfg(not(debug_assertions))]
        let name = fl!("meter-simulated");
        MeterInfo {
            name,
            display_types: vec![
                kind("l", "Generic Non-Refresh Display"),
                kind("e", "LCD, White LED Backlight"),
                kind("b", "LCD, PFS Phosphor LED Backlight"),
            ],
        }
    }

    fn look_for_displays(&self) -> Task<Message> {
        let demo = self.demo;
        cosmic::task::future(async move {
            let found = tokio::task::spawn_blocking(move || job::find_displays(demo)).await;
            Message::Displays(found.unwrap_or_default())
        })
    }

    fn reload_history(&mut self) {
        if let Some(dirs) = &self.dirs {
            for d in &mut self.displays {
                d.history = store::history(&dirs.data, &d.plan.key);
                d.by_eye = store::by_eye(&dirs.data, &d.plan.key);
            }
            let keys: Vec<&str> = self.displays.iter().map(|d| d.plan.key.as_str()).collect();
            self.seen_alike = !store::seen_alike(&dirs.data, &keys).is_empty();
            match setup::load(&dirs.data) {
                Ok(all) => self.setups = all,
                Err(e) => self.notice = Some(not_saved(&fl!("setups-not-read"), &e)),
            }
            self.stale = true;
        }
    }

    /// Reads how the monitors are set, for `then`.
    fn read_states(&self, then: impl FnOnce(States) -> Message + Send + 'static) -> Task<Message> {
        let Some(dirs) = self.dirs.clone() else {
            return Task::none();
        };
        let (plans, demo) = (self.plans(), self.demo);
        cosmic::task::future(async move {
            let read = tokio::task::spawn_blocking(move || job::states(&plans, demo, &dirs)).await;
            then(read.unwrap_or_default())
        })
    }

    fn plans(&self) -> Vec<DisplayPlan> {
        self.displays.iter().map(|d| d.plan.clone()).collect()
    }

    fn status(&self, d: &Found) -> (bool, String) {
        let mut here = self.setups.iter().filter(|s| s.displays.contains_key(&d.plan.key));
        let is = words::Standing {
            state: self.states.get(&d.plan.key),
            setup: here.find(|s| s.in_use(&self.states)).map(|s| s.name.as_str()),
            chosen: Some(self.settings.goal),
        };
        words::status(&d.history, d.by_eye.as_ref(), is, now())
    }

    fn change_setups(&mut self, changed: std::io::Result<Vec<Setup>>) {
        match changed {
            Ok(all) => self.setups = all,
            Err(e) => self.notice = Some(not_saved(&fl!("setups-not-saved"), &e)),
        }
    }

    fn save_settings(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(e) = self.settings.save(path)
        {
            self.notice = Some(not_saved(&fl!("choices-not-saved"), &e));
        }
    }

    fn plan(&self, kind: Kind, only: Option<usize>) -> Option<Plan> {
        let displays: Vec<DisplayPlan> = self
            .displays
            .iter()
            .enumerate()
            .filter(|(i, _)| only.is_none_or(|o| o == *i))
            .map(|(_, d)| DisplayPlan {
                meter_type: match kind {
                    // A check measures as the calibration did.
                    Kind::Check => self.meter_type_for(d, self.calibrated_as(d)),
                    Kind::Calibration => self.meter_type_for(d, None),
                },
                ..d.plan.clone()
            })
            .collect();
        let reference = only
            .filter(|_| kind == Kind::Calibration)
            .and_then(|i| self.reference(i));
        let target = match &reference {
            Some((_, to)) => Target {
                white: to.white_point(),
                luminance: to.white.y,
                ..to.target
            },
            None => self.settings.target(),
        };
        Some(Plan {
            kind,
            goal: self.settings.goal,
            target,
            matched_to: reference.map(|(name, _)| name),
            matching: self.settings.matching && displays.len() > 1,
            as_seen: self.settings.as_seen,
            displays,
            patches: self.settings.patches(),
            zero_first: self.meter.as_ref().is_some_and(MeterInfo::zeroes_first),
            generic_meter: self.meter.as_ref().is_some_and(MeterInfo::needs_import),
            dirs: self.dirs.clone()?,
        })
    }

    /// The calibrated display that one in need of it can be brought to, while they are to
    /// match: it has the chosen goal and is set as it was measured. A match by eye that is
    /// being followed takes calibrating all of them.
    fn reference(&self, index: usize) -> Option<(String, Record)> {
        if !self.settings.matching || (self.settings.as_seen && self.seen_alike) {
            return None;
        }
        let needs = self.displays.get(index)?;
        if self.status(needs).0 {
            return None;
        }
        let mut others = self.displays.iter().enumerate().filter(|(i, _)| *i != index);
        others.find_map(|(_, d)| {
            let state = self.states.get(&d.plan.key);
            let last = store::calibration_for(&d.history, state)?;
            let as_measured = state.is_none_or(|s| last.stands(s));
            (self.status(d).0 && as_measured && last.goal == self.settings.goal)
                .then(|| (d.plan.name.clone(), last.clone()))
        })
    }

    /// The display type to measure `d` with: the picked one, else `used`, else what suits it.
    fn meter_type_for(&self, d: &Found, used: Option<&str>) -> String {
        let types = self.meter.as_ref().map_or(&[][..], |m| &m.display_types);
        let known = self.settings.meter_type(&d.plan.key).or(used);
        settings::display_type(types, known, d.plan.wide_gamut)
    }

    /// The display type of the calibration a display now has.
    fn calibrated_as<'a>(&self, d: &'a Found) -> Option<&'a str> {
        let last = store::calibration_for(&d.history, self.states.get(&d.plan.key));
        last.map(|r| r.meter_type.as_str())
    }

    fn drop_toast(&mut self) {
        self.toast = None;
        self.toast_number += 1;
    }

    /// Puts a toast up, which goes away by itself.
    fn tell(&mut self, toast: Toast) -> Task<Message> {
        self.drop_toast();
        self.toast = Some(toast);
        let number = self.toast_number;
        cosmic::task::future(async move {
            tokio::time::sleep(UNDO_TIME).await;
            Message::ToastExpired(number)
        })
    }

    /// Shows what was deleted with a way back, or nothing when nothing can be put back.
    fn offer_undo(&mut self) -> Task<Message> {
        self.drop_toast();
        let gone = self
            .dirs
            .as_ref()
            .map_or_else(Vec::new, |dirs| setup::removed(&dirs.data));
        let said = match gone.as_slice() {
            [] => return Task::none(),
            [name] => fl!("setup-deleted", name = shared::setup_name(name)),
            names => fl!("setups-deleted", count = names.len()),
        };
        self.tell(Toast::Deleted(said))
    }

    /// Offers what was removed and can still be put back: setups first, and profiles once
    /// no other toast is up.
    fn offer_removed(&mut self) -> Task<Message> {
        let setups = self.offer_undo();
        let profiles = self.dirs.as_ref().map_or(0, |d| store::removed_profile_count(&d.data));
        match self.toast {
            None if profiles > 0 => self.tell(Toast::ProfileRemoved),
            _ => setups,
        }
    }

    /// Ends the toast, and with it the way back.
    fn end_toast(&mut self) {
        let was = self.toast.clone();
        self.drop_toast();
        let Some(dirs) = &self.dirs else { return };
        let done = match was {
            Some(Toast::Deleted(_)) => setup::forget_removed(&dirs.data),
            Some(Toast::Undone(id)) => unfinished::discard(&dirs.data, &id),
            Some(Toast::ProfileRemoved) => store::forget_removed_profiles(&dirs.data),
            Some(Toast::Kept) | None => Ok(()),
        };
        if let Err(e) = done {
            self.notice = Some(not_saved(&fl!("changes-not-saved"), &e));
        }
    }

    /// All the displays of a stored result are connected.
    fn all_here(&self, waiting: &Unfinished) -> bool {
        let connected = |key: &str| self.displays.iter().any(|d| d.plan.key == key);
        waiting.displays.iter().all(|d| connected(&d.key))
    }

    /// Shows the newest result that waits for its answer and has all its displays connected.
    /// Those of other displays go on waiting.
    fn show_unfinished(&mut self) {
        let waiting = self.dirs.as_ref().map_or_else(Vec::new, |d| unfinished::all(&d.data));
        if let Some(found) = waiting.into_iter().find(|w| !w.undone && self.all_here(w)) {
            self.show_result(found);
        }
    }

    fn show_result(&mut self, waiting: Unfinished) {
        self.result = waiting.id();
        let shown = waiting
            .displays
            .into_iter()
            .map(|d| (d.key, d.name, d.record))
            .collect();
        let mut results = Results::new(fl!("calibration-finished"), shown, true);
        // A run that was cut off leaves the monitors as it set them.
        let changed = |key: &str| self.left_changed.iter().any(|d| d.key == key);
        results.note = Some(match self.result.split('+').any(changed) {
            true => fl!("still-changed-note"),
            false => fl!("as-before-note"),
        });
        self.page = Page::Results(results);
    }

    fn remove_profiles(&mut self, profiles: &[PathBuf]) -> Task<Message> {
        let Some(dirs) = &self.dirs else {
            return Task::none();
        };
        let removed = store::remove_profiles(&dirs.data, profiles);
        if let Page::Results(results) = &mut self.page {
            results.look_for_profiles();
        }
        match removed {
            Ok(0) => Task::none(),
            Ok(_) => self.tell(Toast::ProfileRemoved),
            Err(e) => {
                self.notice = Some(not_saved(&fl!("profile-not-removed"), &e));
                Task::none()
            }
        }
    }

    /// The displays that are set as before calibration again while apps may still use a
    /// profile made for other settings: each one's name and those profiles.
    fn left_behind(&self) -> Vec<(String, Vec<PathBuf>)> {
        let Some(before) = self.setups.iter().find(|s| s.name == setup::BEFORE) else {
            return Vec::new();
        };
        let of = |d: &Found| {
            let is = self.states.get(&d.plan.key)?;
            if !before.displays.get(&d.plan.key)?.looks_like(is) {
                return None;
            }
            let wrong = d.history.iter().filter(|r| !r.stands(is) && r.profile.exists());
            let mut profiles: Vec<PathBuf> = wrong.map(|r| r.profile.clone()).collect();
            profiles.sort();
            profiles.dedup();
            (!profiles.is_empty()).then(|| (d.plan.name.clone(), profiles))
        };
        self.displays.iter().filter_map(of).collect()
    }

    /// Installs a result whose run has ended.
    fn keep_later(&mut self) -> Task<Message> {
        let Some(dirs) = self.dirs.clone() else {
            return Task::none();
        };
        let (plans, demo, id) = (self.plans(), self.demo, self.result.clone());
        self.switching = true;
        self.page = Page::Ending(fl!("installing-profile"));
        cosmic::task::future(async move {
            let done = tokio::task::spawn_blocking(move || {
                job::keep_unfinished(&plans, demo, &dirs, &id).map_err(|e| reason(&e))
            });
            Message::KeptLater(done.await.unwrap_or_else(|e| Err(e.to_string())))
        })
    }

    /// Asks for the meter when one is plugged in, and again every few seconds until it answers.
    fn follow_meter(&mut self) -> Task<Message> {
        const RETRY: Duration = Duration::from_secs(5);
        let plugged = self.plugged.meter;
        if plugged != self.meter_plugged {
            self.meter_plugged = plugged;
            self.plugged_at = Instant::now();
            self.meter = None;
            self.asked_for_meter = None;
        }
        let due = match self.asked_for_meter {
            None => true,
            Some((at, waiting)) => !waiting && at.elapsed() > RETRY,
        };
        if !plugged || self.meter.is_some() || !due {
            return Task::none();
        }
        self.asked_for_meter = Some((Instant::now(), true));
        ask_for_meter()
    }

    /// Nothing tells reliably since when the displays have been on, so the user is asked
    /// before every run.
    fn ask_about_warm_up(&mut self, plan: Plan) {
        self.warm_since = Instant::now();
        self.page = Page::WarmUp(plan);
    }

    fn warm_up_left(&self) -> Duration {
        WARM_UP.saturating_sub(self.warm_since.elapsed())
    }

    fn start(&mut self, plan: Plan) {
        self.run_time = session::usual_time(&plan);
        self.notice = None;
        self.checking = plan.kind == Kind::Check;
        self.by_hand = false;
        self.working_on = plan.displays.clone();
        self.job = Some(Job::start(plan, self.demo));
        // The session asks for the meter once it can hear the answer.
        self.page = Page::Running {
            display: 0,
            step: Step::Starting,
            progress: None,
        };
    }

    /// What to tell someone who has walked away, when a run needs them or has ended.
    fn alert(&self, display: usize, step: &Step) -> Option<String> {
        let Step::Place { trouble } = step else { return None };
        let name = self.working_on.get(display)?.sized_name();
        match trouble {
            Some(Trouble::Moved | Trouble::Lost) => Some(fl!("put-meter-back-on", name = name)),
            Some(Trouble::Changed) => Some(fl!("white-changed-on", name = name)),
            _ if display > 0 => Some(fl!("move-meter-to", name = name)),
            _ => None,
        }
    }

    /// A desktop notification.
    fn notify(&self, text: &str) {
        if self.demo {
            return;
        }
        let sent = std::process::Command::new("notify-send")
            .args(["--app-name=Meridian", "--icon", meridian_hw::APP_ID, text])
            .spawn();
        match sent {
            // Waited for elsewhere, so that the window does not.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(_) => cosmic_ext_log::warning!("notification-failed", "A notification could not be shown"),
        }
    }

    fn is_working(&self) -> bool {
        self.job.is_some() || matches!(self.page, Page::Comparing(_))
    }

    /// How often to look for something to do. `None` while there is nothing: each look draws the whole window.
    fn tick(&self) -> Option<Duration> {
        // A run that has shown its result does nothing until it is answered.
        if matches!(&self.page, Page::Results(r) if r.undecided) {
            return Some(Duration::from_secs(1));
        }
        if self.is_working() {
            return Some(Duration::from_millis(100));
        }
        #[cfg(debug_assertions)]
        if !self.script.is_done() {
            return Some(Duration::from_secs(1));
        }
        // The warm-up page counts down.
        let waits = self.stale
            || matches!(self.page, Page::WarmUp(_))
            || !self.demo
                && (self.plugged.outputs != self.outputs
                    || self.plugged.meter != self.meter_plugged
                    || self.meter_plugged && self.meter.is_none());
        waits.then_some(Duration::from_secs(1))
    }

    /// Meridian can cover displays, except where a sandbox keeps it from doing so.
    fn output(&self, connector: &str) -> Option<WlOutput> {
        #[cfg(debug_assertions)]
        let connector = &demo::real_output(connector);
        let found = self.wl_outputs.iter().find(|(_, name)| name == connector);
        found
            .filter(|_| std::env::var_os("FLATPAK_ID").is_none())
            .map(|(output, _)| output.clone())
    }

    /// The monitor's settings can be changed from the computer.
    fn adjustable(&self, key: &str) -> bool {
        !self.states_read || self.states.contains_key(key)
    }

    fn compare(&mut self, beside: usize) {
        let Some(dirs) = self.dirs.clone() else { return };
        let mut moving = self.plans();
        if beside >= moving.len() {
            return;
        }
        let beside = moving.remove(beside);
        moving.retain(|d| self.adjustable(&d.key));
        self.notice = None;
        let plan = meridian_hw::eye::Plan {
            displays: moving.clone(),
            beside: beside.clone(),
            dirs,
        };
        let job = Job::by_eye(plan, self.demo);
        self.page = Page::Comparing(Box::new(Compare::new(job, beside, moving)));
    }

    /// Covers and uncovers the displays as a match by eye goes on.
    fn follow_compare(&mut self) -> Task<Message> {
        let mut page = std::mem::replace(&mut self.page, Page::Home);
        let Page::Comparing(compare) = &mut page else {
            self.page = page;
            return Task::none();
        };
        let covered = compare.follow(|connector| self.output(connector));
        let Some(result) = compare.job.result() else {
            self.page = page;
            return covered;
        };
        let uncovered = compare.uncover();
        let note = compare.note.take();
        drop(page);
        self.notice = match result {
            Ok(Ending::Kept) => note,
            Ok(_) => Some(fl!("settings-unchanged")),
            Err(e) => Some(failure(&e)),
        };
        self.reload_history();
        self.look_for_left_changed();
        covered.chain(uncovered)
    }

    fn look_for_left_changed(&mut self) {
        if let Some(dirs) = &self.dirs {
            self.left_changed = job::left_changed(&self.plans(), dirs);
        }
    }

    fn follow_job(&mut self) -> Task<Message> {
        let Some(job) = &mut self.job else {
            return Task::none();
        };
        // The result first: every event a finished session sent is then already in the queue.
        let result = job.result();
        let events: Vec<Event> = job.events().into_iter().collect();
        let canceled = job.canceled();
        for event in events {
            match event {
                Event::Step {
                    display,
                    step,
                    progress,
                } if !canceled => {
                    if let Some(text) = self.alert(display, &step) {
                        self.notify(&text);
                    }
                    self.by_hand |= matches!(step, Step::Guide { .. });
                    self.page = Page::Running {
                        display,
                        step,
                        progress: Some(progress),
                    };
                }
                Event::Step { .. } => {}
                Event::Notice(text) => {
                    add_notice(&mut self.notice, &text);
                }
                Event::Review(records) => {
                    let of = |(i, r): (usize, Record)| {
                        let d = self.working_on.get(i);
                        let key = d.map_or(String::new(), |d| d.key.clone());
                        (key, d.map_or(String::new(), |d| d.name.clone()), r)
                    };
                    let shown: Vec<_> = records.into_iter().map(of).collect();
                    let title = match self.checking {
                        true => fl!("check-finished"),
                        false => fl!("calibration-finished"),
                    };
                    self.notify(&title);
                    if !self.checking {
                        self.result = unfinished::id(shown.iter().map(|(key, ..)| key.as_str()));
                    }
                    let results = Results::new(title, shown, !self.checking);
                    self.page = Page::Results(results.just_made());
                }
            }
        }
        if canceled && result.is_none() {
            self.page = Page::Ending(fl!("putting-back"));
        }
        let Some(result) = result else {
            return Task::none();
        };
        self.job = None;
        self.reload_history();
        // Only for the run that just ended, however it ended.
        let again = self.again.take();
        match result {
            Ok(Ending::Canceled) if self.by_hand => {
                self.notice = Some(fl!("stopped-by-hand"));
            }
            Ok(Ending::Canceled) => self.notice = Some(fl!("stopped-unchanged")),
            // A check has nothing to keep or undo, so its result stays up.
            Ok(_) if self.checking && matches!(self.page, Page::Results(_)) => return Task::none(),
            Ok(Ending::Kept) if !self.checking => {
                self.page = Page::Home;
                self.look_for_left_changed();
                return self.tell(Toast::Kept);
            }
            Ok(Ending::Undone) => {
                self.page = Page::Home;
                self.look_for_left_changed();
                return match again {
                    Some(only) => self.handle(Message::Calibrate(only)),
                    None => self.tell(Toast::Undone(self.result.clone())),
                };
            }
            Ok(_) => {}
            Err(e) => self.notice = Some(failure(&e)),
        }
        self.page = Page::Home;
        self.look_for_left_changed();
        // a monitor that did not take its settings back keeps its recovery file, so none left means all are back
        if self.left_changed.is_empty()
            && let Some(notice) = &mut self.notice
            && *notice == fl!("run-stopped")
        {
            *notice = fl!("run-stopped-settings-back");
        }
        Task::none()
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Displays(found) => {
                self.looked = true;
                if let Some(dirs) = &self.dirs {
                    self.left_changed = job::left_changed(&found, dirs);
                }
                self.displays = found
                    .into_iter()
                    .map(|plan| Found {
                        plan,
                        history: Vec::new(),
                        by_eye: None,
                    })
                    .collect();
                self.reload_history();
                let first = !std::mem::replace(&mut self.offered, true);
                // A display connected later brings its waiting result with it.
                if matches!(self.page, Page::Home) && self.job.is_none() {
                    self.show_unfinished();
                }
                let waiting = self.dirs.as_ref().map_or_else(Vec::new, |d| unfinished::all(&d.data));
                if first
                    && matches!(self.page, Page::Home)
                    && let Some(undone) = waiting.iter().find(|w| w.undone)
                {
                    return self.tell(Toast::Undone(undone.id()));
                }
            }
            Message::Meter(found) => {
                self.asked_for_meter = Some((Instant::now(), false));
                match found {
                    Ok(meter) => {
                        if meter.is_none() {
                            cosmic_ext_log::debug!("no-meter", "spotread finds no meter");
                        }
                        self.meter = meter;
                        self.meter_error = None;
                    }
                    Err(e) => self.meter_error = Some(e),
                }
            }
            Message::Goal(index) => {
                if let Some(goal) = Goal::ALL.get(index) {
                    self.settings.goal = *goal;
                    self.save_settings();
                }
            }
            Message::Matching(on) => {
                self.settings.matching = on;
                self.save_settings();
            }
            Message::AsSeen(on) => {
                self.settings.as_seen = on;
                self.save_settings();
            }
            Message::Expert => self.expert = !self.expert,
            Message::Help => self.help = !self.help,
            Message::About => self.toggle_show_context(),
            Message::Scrolled(to) => self.scrolled = to,
            Message::PageShown => return scroll_to(PAGE.clone(), self.scrolled.into()),
            Message::OpenLink(url) => {
                if let Err(e) = std::process::Command::new("xdg-open").arg(url).spawn() {
                    self.notice = Some(not_saved(&fl!("link-not-opened"), &e));
                }
            }
            Message::White(index) => {
                if let Some(white) = WHITES.get(index) {
                    self.settings.change_target(|t| t.white = *white);
                    self.save_settings();
                }
            }
            Message::Luminance(value) => {
                self.settings.change_target(|t| t.luminance = f64::from(value));
                self.save_settings();
            }
            Message::DefaultTarget => {
                self.settings.use_default_target();
                self.save_settings();
            }
            Message::Thorough(index) => {
                self.settings.thorough = index == 1;
                self.save_settings();
            }
            Message::MeterType(display, index) => {
                let letter = self.meter.as_ref().and_then(|m| m.display_types.get(index));
                if let (Some(d), Some(t)) = (self.displays.get(display), letter) {
                    self.settings.set_meter_type(&d.plan.key, &t.letter);
                    self.save_settings();
                }
            }
            Message::Enter => {
                // Only the meter's place is confirmed this way, the page's one main button.
                if let Page::Running {
                    step: Step::Place { .. },
                    ..
                } = self.page
                {
                    return self.handle(Message::Command(Command::Continue));
                }
            }
            Message::Calibrate(only) => {
                if let Some(plan) = self.plan(Kind::Calibration, only) {
                    self.ask_about_warm_up(plan);
                }
            }
            Message::Check(index) => {
                if let Some(d) = self.displays.get(index)
                    && let Some(last) = store::calibration_for(&d.history, self.states.get(&d.plan.key))
                    && !last.profile.exists()
                {
                    self.notice = Some(fl!("profile-was-removed", name = d.plan.sized_name()));
                } else if let Some(plan) = self.plan(Kind::Check, Some(index)) {
                    self.ask_about_warm_up(plan);
                }
            }
            Message::Results(index) => {
                if let Some(d) = self.displays.get(index)
                    && let Some(last) = d.history.last()
                {
                    let shown = vec![(d.plan.key.clone(), d.plan.name.clone(), last.clone())];
                    self.notice = None;
                    self.page = Page::Results(Results::new(fl!("last-results"), shown, false));
                }
            }
            Message::WarmedUp => {
                if let Page::WarmUp(plan) = std::mem::replace(&mut self.page, Page::Home) {
                    self.start(plan);
                }
            }
            Message::MeasureAgain => {
                let Page::Results(results) = &self.page else {
                    return Task::none();
                };
                // One display's result is measured again alone.
                let only = results
                    .only()
                    .and_then(|key| self.displays.iter().position(|d| d.plan.key == key));
                if let Some(job) = &self.job {
                    job.send(Command::Undo);
                    self.again = Some(only);
                    self.page = Page::Ending(fl!("putting-back"));
                } else {
                    return self.handle(Message::Calibrate(only));
                }
            }
            Message::CalibrateAgain => {
                let Page::Results(results) = &self.page else {
                    return Task::none();
                };
                // Matched displays are calibrated together.
                let only = results
                    .only()
                    .and_then(|key| self.displays.iter().position(|d| d.plan.key == key))
                    .filter(|_| !self.settings.matching || self.displays.len() == 1);
                return self.handle(Message::Calibrate(only));
            }
            Message::Command(command) => {
                // A result whose run has ended is answered here.
                if self.job.is_none() && matches!(&self.page, Page::Results(r) if r.undecided) {
                    match command {
                        Command::Keep => return self.keep_later(),
                        Command::Undo => {
                            if let Some(dirs) = &self.dirs
                                && let Err(e) = unfinished::set_undone(&dirs.data, &self.result, true)
                            {
                                self.notice = Some(not_saved(&fl!("changes-not-saved"), &e));
                            }
                            self.page = Page::Home;
                            return self.tell(Toast::Undone(self.result.clone()));
                        }
                        Command::Continue | Command::StartOver | Command::BrightnessOnly => {}
                    }
                }
                if let Some(job) = &self.job {
                    job.send(command);
                }
                match command {
                    Command::Keep => self.page = Page::Ending(fl!("installing-profile")),
                    Command::Undo => self.page = Page::Ending(fl!("putting-back")),
                    Command::BrightnessOnly => {}
                    // The question about the meter is answered, so its button goes.
                    Command::Continue | Command::StartOver => {
                        if let Page::Running { step, .. } = &mut self.page
                            && matches!(step, Step::Place { .. } | Step::Zero { .. })
                        {
                            *step = Step::Starting;
                        }
                    }
                }
            }
            Message::Output(output, name) => {
                self.wl_outputs.retain(|(o, _)| *o != output);
                if let Some(name) = name {
                    self.wl_outputs.push((output, name));
                } else if let Page::Comparing(compare) = &mut self.page {
                    return compare.lost(&output);
                }
            }
            Message::ByEye => {
                // One that cannot be moved has to be the one that looks right.
                match self.displays.iter().position(|d| !self.adjustable(&d.plan.key)) {
                    Some(fixed) => self.compare(fixed),
                    None => self.page = Page::ChooseByEye,
                }
            }
            Message::Beside(index) => self.compare(index),
            Message::Eye(press) => {
                if let Page::Comparing(compare) = &mut self.page {
                    return compare.press(press);
                }
            }
            Message::Cancel => match (&self.job, &mut self.page) {
                // Only Keep and Undo answer a new result.
                (_, Page::Results(r)) if r.undecided => {}
                (None, Page::Comparing(compare)) => return compare.cancel(),
                (Some(job), _) => {
                    job.cancel();
                    self.page = Page::Ending(fl!("putting-back"));
                }
                (None, Page::WarmUp(_) | Page::Results(_) | Page::ChooseByEye) => self.page = Page::Home,
                _ => {}
            },
            Message::Plugged(plugged) => self.plugged = plugged,
            Message::Tick => {
                let told = self.follow_job();
                let covers = Task::batch([told, self.follow_compare()]);
                #[cfg(debug_assertions)]
                if let Some(next) = self.script.next(
                    match &self.page {
                        Page::Comparing(c) => !c.is_ready(),
                        _ => self.job.is_some() || self.switching || !self.looked,
                    },
                    matches!(
                        &self.page,
                        Page::Running {
                            step: Step::Place { .. } | Step::Zero { .. },
                            ..
                        }
                    ),
                    matches!(&self.page, Page::Results(r) if r.undecided),
                ) {
                    return covers.chain(cosmic::Application::update(self, next));
                }
                if self.is_working() || self.recovering || self.switching {
                    return covers;
                }
                if std::mem::take(&mut self.stale) {
                    return covers.chain(self.read_states(Message::States));
                }
                if self.demo {
                    return covers;
                }
                if self.plugged.outputs != self.outputs {
                    self.outputs = self.plugged.outputs.clone();
                    return self.look_for_displays();
                }
                return self.follow_meter();
            }
            Message::Recover => {
                self.recovering = true;
                let (displays, dirs, demo) = (self.left_changed.clone(), self.dirs.clone(), self.demo);
                return cosmic::task::future(async move {
                    let done = tokio::task::spawn_blocking(move || match dirs {
                        Some(dirs) => job::recover(&displays, demo, &dirs).map_err(|e| reason(&e)),
                        None => Ok(()),
                    });
                    Message::Recovered(done.await.unwrap_or_else(|e| Err(e.to_string())))
                });
            }
            Message::KeepCurrent => {
                self.notice = None;
                if let Some(dirs) = &self.dirs
                    && let Err(e) = job::keep_current(&self.left_changed, dirs)
                {
                    self.notice = Some(not_done(&fl!("settings-not-kept"), &reason(&e)));
                }
                self.recovery_failed = false;
                return self.look_for_displays();
            }
            Message::Recovered(result) => {
                self.recovering = false;
                self.recovery_failed = result.is_err();
                self.notice = Some(match result {
                    Ok(()) => fl!("settings-back"),
                    Err(e) => not_done(&fl!("not-all-put-back"), &e),
                });
                return self.look_for_displays();
            }
            Message::ImportData => {
                return cosmic::task::future(async {
                    let dialog = file_chooser::open::Dialog::new().title(fl!("choose-installer"));
                    let Ok(chosen) = dialog.open_file().await else {
                        return Message::Imported(None);
                    };
                    let Ok(path) = chosen.url().to_file_path() else {
                        return Message::Imported(None);
                    };
                    let done = tokio::task::spawn_blocking(move || spotread::import_maker_data(&path)).await;
                    Message::Imported(Some(done.unwrap_or_else(|e| Err(e.to_string()))))
                });
            }
            Message::Imported(None) => {}
            Message::Imported(Some(Ok(()))) => {
                self.notice = Some(fl!("data-imported"));
                return ask_for_meter();
            }
            Message::Imported(Some(Err(e))) => self.notice = Some(fl!("nothing-imported", why = e)),
            Message::OpenFiles(index) => {
                if let (Some(dirs), Some(d)) = (&self.dirs, self.displays.get(index)) {
                    let opened = std::process::Command::new("xdg-open")
                        .arg(dirs.data.join(&d.plan.key))
                        .spawn();
                    if let Err(e) = opened {
                        self.notice = Some(not_saved(&fl!("folder-not-opened"), &e));
                    }
                }
            }
            Message::Focused => self.stale = true,
            Message::States(states) => {
                self.states = states;
                self.states_read = true;
            }
            Message::SetupName(name) => self.setup_name = name,
            Message::SaveSetup => {
                let name = self.setup_name.trim().to_string();
                if !name.is_empty() && self.busy().is_none() {
                    self.switching = true;
                    return self.read_states(|states| Message::SetupRead(name, states));
                }
            }
            Message::SetupRead(name, states) => {
                self.switching = false;
                if states.is_empty() {
                    self.notice = Some(fl!("nothing-to-save"));
                } else if let Some(dirs) = &self.dirs {
                    let silent = self.displays.iter().filter(|d| !states.contains_key(&d.plan.key));
                    let silent: Vec<String> = silent.map(|d| d.plan.sized_name()).collect();
                    self.notice = (!silent.is_empty()).then(|| fl!("did-not-answer", names = words::all_of(&silent)));
                    let added = setup::add(&dirs.data, Setup::new(&name, states.clone()));
                    if added.is_ok() {
                        self.setup_name.clear();
                    }
                    self.change_setups(added);
                    self.states = states;
                    // The toast names only what can still be put back.
                    return self.offer_undo();
                }
            }
            Message::UseSetup(index) => {
                if let (Some(setup), Some(dirs), None) = (self.setups.get(index), &self.dirs, self.busy()) {
                    let (setup, dirs, plans, demo) = (setup.clone(), dirs.clone(), self.plans(), self.demo);
                    self.switching = true;
                    self.notice = None;
                    return cosmic::task::future(async move {
                        let done = tokio::task::spawn_blocking(move || {
                            job::use_setup(&setup, &plans, demo, &dirs).map_err(|e| reason(&e))
                        });
                        Message::SetupUsed(done.await.unwrap_or_else(|e| Err(e.to_string())))
                    });
                }
            }
            Message::SetupUsed(result) => {
                self.switching = false;
                self.stale = true;
                self.notice = result.err().map(|e| not_done(&fl!("setup-not-used"), &e));
                self.look_for_left_changed();
            }
            Message::AskRemoveSetup(index) => {
                let Some(name) = self.setups.get(index).map(|s| s.name.clone()) else {
                    return Task::none();
                };
                if name == setup::BEFORE {
                    self.removing = Some(name);
                    // Once the question is drawn.
                    return cosmic::task::future(async {
                        tokio::time::sleep(Duration::from_millis(60)).await;
                        Message::FocusDialog
                    });
                }
                if let Some(dirs) = &self.dirs {
                    let left = setup::set_aside(&dirs.data, &name);
                    self.change_setups(left);
                    return self.offer_undo();
                }
            }
            Message::FocusDialog => return widget::button::focus(DIALOG_CANCEL.clone()),
            Message::RemoveSetup(yes) => {
                if let (Some(name), true, Some(dirs)) = (self.removing.take(), yes, &self.dirs) {
                    let left = setup::remove(&dirs.data, &name);
                    self.change_setups(left);
                }
            }
            Message::BringBack => {
                let Some(Toast::Undone(id)) = self.toast.clone() else {
                    return Task::none();
                };
                self.drop_toast();
                if let Some(dirs) = self.dirs.clone() {
                    if let Err(e) = unfinished::set_undone(&dirs.data, &id, false) {
                        self.notice = Some(not_saved(&fl!("changes-not-saved"), &e));
                    }
                    if let Some(waiting) = unfinished::load(&dirs.data, &id).filter(|w| self.all_here(w)) {
                        self.show_result(waiting);
                    }
                }
            }
            Message::KeptLater(result) => {
                self.switching = false;
                self.page = Page::Home;
                self.notice = result.err().map(|e| not_done(&fl!("result-not-kept"), &e));
                self.reload_history();
                self.look_for_left_changed();
                if self.notice.is_some() {
                    self.show_unfinished();
                } else {
                    return self.tell(Toast::Kept);
                }
            }
            Message::ShowProfiles => {
                if let Some(dirs) = &self.dirs
                    && let Err(e) = std::process::Command::new("xdg-open").arg(&dirs.profiles).spawn()
                {
                    self.notice = Some(not_saved(&fl!("folder-not-opened"), &e));
                }
            }
            Message::CopyProfilePath(at) => {
                if let Page::Results(results) = &self.page
                    && let Some(path) = results.profile(at)
                {
                    return cosmic::iced::clipboard::write(path.display().to_string());
                }
            }
            Message::RemoveProfile(at) => {
                if let Page::Results(results) = &self.page
                    && let Some(path) = results.profile(at).map(PathBuf::from)
                {
                    return self.remove_profiles(&[path]);
                }
            }
            Message::RemoveProfiles => {
                let all: Vec<PathBuf> = self.left_behind().into_iter().flat_map(|(_, p)| p).collect();
                return self.remove_profiles(&all);
            }
            Message::UndoProfiles => {
                self.drop_toast();
                if let Some(dirs) = &self.dirs
                    && let Err(e) = store::restore_profiles(&dirs.data)
                {
                    self.notice = Some(not_saved(&fl!("profile-not-put-back"), &e));
                }
                if let Page::Results(results) = &mut self.page {
                    results.look_for_profiles();
                }
            }
            Message::UndoRemove => {
                self.drop_toast();
                if let Some(dirs) = &self.dirs {
                    let all = setup::put_back_removed(&dirs.data);
                    self.change_setups(all);
                }
                return self.offer_removed();
            }
            Message::CloseToast => {
                self.end_toast();
                return self.offer_removed();
            }
            Message::ToastExpired(number) => {
                if number == self.toast_number {
                    self.end_toast();
                    return self.offer_removed();
                }
            }
            Message::CloseWarning => self.notice = None,
            Message::Dismiss => {
                self.notice = None;
                if self.job.is_none() {
                    self.page = Page::Home;
                }
            }
        }
        Task::none()
    }
}

/// The scrolling page.
static PAGE: LazyLock<widget::Id> = LazyLock::new(widget::Id::unique);
/// The sections' widest; the page's own padding is 16 a side.
const PAGE_WIDTH: f32 = 800.0;
/// A window this wide has room for the page and the drawer side by side.
const SHARES_WITH_DRAWER: f32 = 880.0;

/// Whether the drawer goes beside the page, at a window width and the toolkit's zoom.
fn drawer_beside(width: f32, scale: f32) -> bool {
    width / scale >= SHARES_WITH_DRAWER
}

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = meridian_hw::APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, flags: Flags) -> (Self, Task<Message>) {
        core.set_header_title(APP_NAME.into());
        let demo_root = std::env::temp_dir().join(format!("meridian-demo-{}", std::process::id()));
        let (dirs, settings_path) = if flags.demo {
            let dirs = Dirs {
                data: demo_root.join("data"),
                profiles: demo_root.join("icc"),
                recovery: demo_root.join("restore"),
            };
            (Some(dirs), Some(demo_root.join("settings.json")))
        } else {
            (Dirs::standard(), Settings::path())
        };
        #[cfg(debug_assertions)]
        if flags.demo {
            demo::leave_damaged_recovery(&demo_root.join("restore"));
        }
        let mut notice = dirs.is_none().then(|| fl!("home-not-found"));
        let settings = match settings_path.as_deref().map(Settings::load) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                notice = Some(not_saved(&fl!("choices-not-read"), &e));
                Settings::default()
            }
            None => Settings::default(),
        };
        let plugged = Plugged::read();
        let mut app = App {
            core,
            about: about::info(),
            scrolled: AbsoluteOffset::default(),
            demo: flags.demo,
            dirs,
            settings,
            settings_path,
            displays: Vec::new(),
            looked: false,
            meter: flags.demo.then(Self::simulated_meter),
            meter_plugged: flags.demo,
            plugged_at: Instant::now(),
            meter_error: None,
            left_changed: Vec::new(),
            recovering: false,
            recovery_failed: false,
            outputs: plugged.outputs.clone(),
            plugged,
            wl_outputs: Vec::new(),
            states: States::new(),
            states_read: false,
            stale: false,
            seen_alike: false,
            setups: Vec::new(),
            removing: None,
            toast: None,
            toast_number: 0,
            offered: false,
            result: String::new(),
            again: None,
            setup_name: String::new(),
            switching: false,
            asked_for_meter: None,
            warm_since: Instant::now(),
            expert: false,
            help: false,
            page: Page::Home,
            job: None,
            working_on: Vec::new(),
            run_time: Duration::ZERO,
            checking: false,
            by_hand: false,
            notice,
            #[cfg(debug_assertions)]
            script: demo::Script::from_env(),
        };
        let title = match app.core.main_window_id() {
            Some(id) => app.core_title(id),
            None => Task::none(),
        };
        let displays = app.look_for_displays();
        // Setups and profiles removed just before the app closed can still be put back.
        let undo = app.offer_removed();
        (app, Task::batch([title, displays, undo]))
    }

    fn dbus_activation(&mut self, _: cosmic::dbus_activation::Message) -> Task<Message> {
        match self.core.main_window_id() {
            Some(id) => cosmic::iced::window::gain_focus(id),
            None => Task::none(),
        }
    }

    /// Returns only once a running session has put the monitors back.
    fn on_app_exit(&mut self) -> Option<Message> {
        self.job = None;
        None
    }

    fn on_window_resize(&mut self, id: cosmic::iced::window::Id, width: f32, _: f32) {
        if self.core.main_window_id() == Some(id) {
            self.core.window.context_is_overlay = !drawer_beside(width, self.core.scale_factor());
            // Brings the toolkit's own narrow-window flag up to date.
            let shown = self.core.show_context();
            self.core.set_show_context(shown);
        }
    }

    fn context_drawer(&self) -> ContextDrawer<'_, Message> {
        let about = widget::about(&self.about, |url| Message::OpenLink(url.to_string()));
        widget::context_drawer(keys::space_presses(about), Message::About)
    }

    fn on_escape(&mut self) -> Task<Message> {
        if self.removing.take().is_some() {
            return Task::none();
        }
        if self.core.show_context() {
            return self.update(Message::About);
        }
        self.update(Message::Cancel)
    }

    fn subscription(&self) -> Subscription<Message> {
        let outputs = event::listen_with(|event, status, _| match event {
            event::Event::PlatformSpecific(PlatformSpecific::Wayland(wayland::Event::Output(change, output))) => {
                let name = match change {
                    wayland::OutputEvent::Created(info) => Some(info?.name?),
                    wayland::OutputEvent::InfoUpdate(info) => Some(info.name?),
                    wayland::OutputEvent::Removed => None,
                };
                Some(Message::Output(output, name))
            }
            event::Event::Window(cosmic::iced::window::Event::Focused) => Some(Message::Focused),
            event::Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Enter),
                repeat: false,
                ..
            }) if status == event::Status::Ignored => Some(Message::Enter),
            _ => None,
        });
        Subscription::batch([
            self.tick().map_or_else(Subscription::none, |every| {
                cosmic::iced::time::every(every).map(|_| Message::Tick)
            }),
            Subscription::run(watch_plugged),
            outputs,
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let page = std::mem::discriminant(&self.page);
        let task = self.handle(message);
        if std::mem::discriminant(&self.page) == page {
            return task;
        }
        // Every page starts at its top.
        self.scrolled = AbsoluteOffset::default();
        Task::batch([task, scroll_to(PAGE.clone(), self.scrolled.into())])
    }

    fn dialog(&self) -> Option<Element<'_, Message>> {
        let name = self.removing.as_ref()?;
        let cancel = widget::button::standard(fl!("cancel"))
            .id(DIALOG_CANCEL.clone())
            .on_press(Message::RemoveSetup(false));
        let dialog = widget::dialog()
            .title(fl!("delete-question", name = shared::setup_name(name)))
            .body(fl!("delete-before-body"))
            .primary_action(widget::button::destructive(fl!("delete")).on_press(Message::RemoveSetup(true)))
            .secondary_action(cancel);
        Some(keys::space_presses(dialog))
    }

    fn view_window(&self, id: cosmic::iced::window::Id) -> Element<'_, Message> {
        match &self.page {
            Page::Comparing(compare) => keys::space_presses(compare.cover(id)),
            // A cover that is on its way out.
            _ => widget::space::horizontal().into(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = if matches!(self.page, Page::WarmUp(_) | Page::Running { .. }) {
            // The buttons sit under the text, and stay at the bottom of a window too low for both.
            cosmic::iced::widget::responsive(move |size| {
                let space = theme::spacing();
                let row_height = f32::from(space.space_xxs + space.space_l + space.space_s);
                let page = widget::container(self.scrolled_page()).max_height((size.height - row_height).max(0.0));
                widget::column::with_children(std::iter::once(page.into()).chain(self.kept_row().map(bottom_row)))
                    .into()
            })
            .into()
        } else if let Some(row) = self.kept_row() {
            let mut scrolls: Element<'_, Message> = self.scrolled_page().height(Length::Fill).into();
            // The pages that delete something.
            if matches!(self.page, Page::Home | Page::Results(_)) {
                scrolls = self.under_toast(scrolls);
            }
            widget::column::with_children(vec![scrolls, bottom_row(row)]).into()
        } else {
            self.scrolled_page().into()
        };
        keys::space_presses(content)
    }
}

/// A single step: large, centered, nothing else on the page.
/// The buttons of a page, under what scrolls.
fn bottom_row(row: Element<'_, Message>) -> Element<'_, Message> {
    let space = theme::spacing();
    let row = widget::container(row)
        .max_width(PAGE_WIDTH + 2.0 * f32::from(space.space_s))
        .padding([space.space_xxs, space.space_s, space.space_s, space.space_s]);
    widget::container(row).center_x(Length::Fill).into()
}

fn centered<'a>(children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    widget::container(
        widget::column::with_children(children)
            .spacing(theme::spacing().space_s)
            .max_width(460)
            .align_x(Alignment::Center),
    )
    .padding([theme::spacing().space_xxl, 0, 0, 0])
    .center_x(Length::Fill)
    .into()
}

fn ending<'a>(what: &str) -> Element<'a, Message> {
    centered(vec![
        widget::progress_bar::indeterminate_circular().size(40.0).into(),
        widget::text::title3(fl!("ending", what = what)).into(),
    ])
}

fn centered_text<'a>(text: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, Message> {
    widget::text::body(text).align_x(Alignment::Center).into()
}

fn bar<'a>(done: f32) -> Element<'a, Message> {
    widget::progress_bar::determinate_linear(done.clamp(0.0, 1.0))
        .width(Length::Fill)
        .into()
}

impl App {
    fn core_title(&mut self, id: cosmic::iced::window::Id) -> Task<Message> {
        self.set_window_title(APP_NAME.into(), id)
    }

    fn choose_by_eye(&self) -> Element<'_, Message> {
        let choices = self.displays.iter().enumerate().map(|(i, d)| -> Element<'_, Message> {
            let choose = widget::button::standard(d.plan.sized_name());
            choose.on_press(Message::Beside(i)).into()
        });
        run_page(vec![
            self.desk(None, art::Screen::Picture),
            widget::text::title3(fl!("which-looks-right")).into(),
            centered_text(fl!("adjust-other")),
            widget::column::with_children(choices.collect::<Vec<_>>())
                .spacing(theme::spacing().space_xxs)
                .align_x(Alignment::Center)
                .into(),
        ])
    }

    /// The row a page keeps in sight below what scrolls, if it has one.
    /// The page itself, which scrolls when the window cannot hold it.
    fn scrolled_page(&self) -> cosmic::iced::widget::Scrollable<'_, Message, cosmic::Theme> {
        let page = match &self.page {
            Page::Home => self.home(),
            Page::WarmUp(_) => self.warm_up(),
            Page::Running {
                display,
                step,
                progress,
            } => self.running(*display, step, progress.as_ref()),
            Page::Results(results) => results::view(results, self.expert, self.settings.goal),
            Page::ChooseByEye => self.choose_by_eye(),
            Page::Comparing(compare) => self.comparing(compare),
            Page::Ending(what) => ending(what),
        };
        // Home places it below the row about an interrupted run.
        let notice = match &self.page {
            Page::Running { .. } | Page::Results(_) => self.notice.as_deref(),
            _ => None,
        };
        let notice = notice.map(|n| widget::warning(n).on_close(Message::CloseWarning).into());
        let page = widget::column::with_children(notice.into_iter().chain([page]))
            .spacing(theme::spacing().space_xs)
            .max_width(PAGE_WIDTH + 2.0 * f32::from(theme::spacing().space_s))
            .padding([
                0,
                theme::spacing().space_s,
                if self.kept_row().is_some() {
                    theme::spacing().space_xxs
                } else {
                    theme::spacing().space_m
                },
                theme::spacing().space_s,
            ]);
        // A drawer laid over the page rebuilds it at the top, so the scroll place is put back when it shows.
        let page = cosmic::iced::widget::sensor(widget::container(page).center_x(Length::Fill))
            .on_show(|_| Message::PageShown);
        widget::scrollable(page)
            .id(PAGE.clone())
            .on_scroll(|v| Message::Scrolled(v.absolute_offset()))
    }

    fn kept_row(&self) -> Option<Element<'_, Message>> {
        match &self.page {
            Page::Home => Some(self.calibrate_row()),
            Page::WarmUp(_) => Some(self.warm_up_buttons()),
            Page::Running { step, .. } => Some(run_buttons(step)),
            Page::ChooseByEye => {
                let cancel = widget::button::text(fl!("cancel")).on_press(Message::Cancel);
                let row = widget::row::with_children(vec![widget::space::horizontal().into(), cancel.into()]);
                Some(row.into())
            }
            Page::Comparing(compare) if compare.ending.is_none() => compare.buttons(),
            Page::Results(results) => Some(results::buttons(results)),
            _ => None,
        }
    }

    fn warm_up_buttons(&self) -> Element<'_, Message> {
        let start = widget::button::suggested(if self.warm_up_left().is_zero() {
            shared::continue_label()
        } else {
            fl!("have-been-on")
        });
        button_row(vec![
            widget::button::text(fl!("cancel")).on_press(Message::Cancel).into(),
            start.on_press(Message::WarmedUp).into(),
        ])
    }

    fn comparing<'a>(&'a self, compare: &'a Compare) -> Element<'a, Message> {
        if let Some(what) = &compare.ending {
            return ending(what);
        }
        // With the sliders up, the drawing of the desk would push them out of sight.
        if compare.is_ready() {
            let controls = widget::column::with_children(compare.page())
                .spacing(theme::spacing().space_s)
                .align_x(Alignment::Center);
            return widget::container(controls)
                .center_x(Length::Fill)
                .padding([theme::spacing().space_xxs, 0, 0, 0])
                .into();
        }
        let mut parts = vec![self.desk(None, art::Screen::Picture)];
        parts.extend(compare.page());
        run_page(parts)
    }

    /// Why nothing can be changed on the displays now, or `None` when it can.
    fn busy(&self) -> Option<String> {
        if self.recovering {
            return Some(fl!("putting-back-now"));
        }
        if self.switching {
            return Some(fl!("setting-up"));
        }
        (!self.left_changed.is_empty()).then(|| fl!("put-back-first"))
    }

    /// Why calibration cannot start, or `None` when it can.
    fn blocked(&self) -> Option<String> {
        if let Some(e) = &self.meter_error {
            return Some(e.clone());
        }
        if self.recovering {
            return self.busy();
        }
        if self.looked && self.displays.is_empty() {
            return Some(fl!("no-display"));
        }
        if !self.meter_plugged {
            return Some(fl!("needs-colorimeter"));
        }
        if self.meter.is_none() {
            return Some(if self.plugged_at.elapsed() < METER_PATIENCE {
                fl!("meter-getting-ready")
            } else {
                fl!("meter-silent")
            });
        }
        self.busy()
    }

    fn home(&self) -> Element<'_, Message> {
        let mut page: Vec<Element<'_, Message>> = Vec::new();
        if !self.left_changed.is_empty() {
            let names = self.left_changed.iter().map(|d| shared::display_name(&d.name));
            let names: Vec<String> = names.collect();
            let idle = !self.recovering;
            let mut buttons: Vec<Element<'_, Message>> = Vec::new();
            if self.recovery_failed {
                let keep = widget::button::standard(fl!("keep-current"));
                buttons.push(keep.on_press_maybe(idle.then_some(Message::KeepCurrent)).into());
            }
            let back = widget::button::suggested(fl!("put-back"));
            buttons.push(back.on_press_maybe(idle.then_some(Message::Recover)).into());
            page.push(
                ui::section()
                    .add(
                        ui::item::builder(fl!("interrupted"))
                            .description(words::all_of(&names))
                            .control(widget::row::with_children(buttons).spacing(theme::spacing().space_xxs)),
                    )
                    .into(),
            );
        }
        if let Some(notice) = &self.notice {
            page.push(widget::warning(notice.as_str()).on_close(Message::Dismiss).into());
        }
        if !self.displays.is_empty() {
            page.push(self.desk(None, art::Screen::Picture));
        }
        page.push(self.goal_section());
        page.push(self.displays_section());
        if !self.states.is_empty() {
            page.push(self.setups_section());
        }
        let label = if self.expert { fl!("hide-expert") } else { fl!("expert") };
        page.push(widget::button::text(label).on_press(Message::Expert).into());
        if self.expert {
            page.push(self.target_section());
            page.extend((0..self.displays.len()).map(|i| self.measured_section(i)));
        }
        let about = widget::list::button(widget::text::body(about::label())).on_press(Message::About);
        page.push(ui::section().add(about).into());
        ui::view_column(page).spacing(theme::spacing().space_m).into()
    }

    /// The displays as they stand on the desk. With `on`, only that one is meant: it shows
    /// `screen` with the meter on it, and the others are faded.
    fn desk(&self, on: Option<&str>, screen: art::Screen) -> Element<'_, Message> {
        let monitors: Vec<art::Monitor> = self
            .displays
            .iter()
            .map(|d| {
                let this = on == Some(d.plan.key.as_str());
                art::Monitor {
                    desk: d.plan.desk,
                    screen: if this { screen } else { art::Screen::Picture },
                    badge: match self.status(d) {
                        _ if on.is_some() => None,
                        (true, _) => Some(art::Badge::Good),
                        (false, _) if d.history.is_empty() => None,
                        (false, _) => Some(art::Badge::Drifted),
                    },
                    meter: this,
                    faded: on.is_some() && !this,
                }
            })
            .collect();
        let drawing = widget::svg(art::desk(&monitors, self.settings.matching)).width(Length::Fill);
        let drawing = widget::container(drawing).max_width(art::DESK.0);
        widget::container(drawing).center_x(Length::Fill).into()
    }

    fn goal_section(&self) -> Element<'_, Message> {
        let s = &self.settings;
        let cards = Goal::ALL.iter().enumerate().map(|(i, goal)| -> Element<'_, Message> {
            let name = words::goal_name(*goal);
            // With no meter there is nothing a goal could be chosen for.
            let usable = self.meter_plugged;
            let picture = widget::svg(art::goal(*goal))
                .opacity(if usable { 1.0 } else { 0.4 })
                .width(Length::Fill);
            let chosen = *goal == s.goal;
            let label = if chosen {
                widget::text::heading(name)
            } else {
                widget::text::body(name)
            };
            let label = label.align_x(Alignment::Center);
            // The default class puts a filled shape behind the picture.
            let card = widget::button::custom_image_button(picture, None)
                .class(art::card_style(chosen))
                .selected(chosen)
                .on_press_maybe(usable.then_some(Message::Goal(i)))
                .width(Length::Fill);
            let card = widget::container(card).max_width(art::CARD.0);
            widget::column::with_children(vec![card.into(), label.into()])
                .spacing(theme::spacing().space_xxs)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .into()
        });
        let goals = widget::column::with_children(vec![
            widget::text::heading(fl!("calibrate-for")).into(),
            widget::row::with_children(cards.collect::<Vec<_>>())
                .spacing(theme::spacing().space_xs)
                .into(),
            centered_text(words::goal_detail(s.goal)),
        ])
        .spacing(theme::spacing().space_xs)
        .align_x(Alignment::Center)
        .width(Length::Fill);
        let chosen = s.target().luminance;
        let mut about = words::brightness(chosen, s.goal.target().luminance);
        about = fl!("brightness-next", brightness = about);
        let brightness = widget::slider(80..=300, chosen.round() as i32, Message::Luminance)
            .step(10)
            .width(Length::Fixed(200.0));
        let mut section = ui::section().add(goals).add(
            ui::item::builder(shared::brightness())
                .description(about)
                .control(brightness),
        );
        if self.displays.len() > 1 {
            let mut item = ui::item::builder(fl!("match-displays"));
            if s.matching && s.goal == Goal::Vivid {
                item = item.description(fl!("match-vivid-note"));
            }
            section = section.add(item.toggler(s.matching, Message::Matching));
            if s.matching && self.seen_alike {
                section = section.add(
                    ui::item::builder(fl!("follow-by-eye"))
                        .description(fl!("follow-by-eye-detail"))
                        .toggler(s.as_seen, Message::AsSeen),
                );
            }
        }
        section.into()
    }

    fn displays_section(&self) -> Element<'_, Message> {
        let mut section = ui::section().title(fl!("displays"));
        if !self.looked {
            return section.add(widget::text::body(fl!("looking-for-displays"))).into();
        }
        let ready = self.blocked().is_none();
        let together = self.settings.matching && self.displays.len() > 1;
        for (i, d) in self.displays.iter().enumerate() {
            let (good, status) = self.status(d);
            let mut buttons: Vec<Element<'_, Message>> = Vec::new();
            if good {
                buttons.push(
                    widget::icon::from_name("object-select-symbolic")
                        .size(16)
                        .symbolic(true)
                        .icon()
                        .into(),
                );
            }
            if d.history.iter().any(|r| r.kind == Kind::Calibration) {
                buttons.push(
                    widget::button::text(fl!("results"))
                        .on_press(Message::Results(i))
                        .into(),
                );
                let check = widget::button::standard(fl!("check"));
                buttons.push(check.on_press_maybe(ready.then_some(Message::Check(i))).into());
            }
            let alone = together && self.reference(i).is_some();
            if (!together && self.displays.len() > 1) || alone {
                // The missing file is the one main thing while it is missing, and calibrating
                // all of them while they are to match.
                let calibrate = if alone || self.needs_import() {
                    widget::button::standard(fl!("calibrate"))
                } else {
                    widget::button::suggested(fl!("calibrate"))
                };
                buttons.push(
                    calibrate
                        .on_press_maybe(ready.then_some(Message::Calibrate(Some(i))))
                        .into(),
                );
            }
            let controls = widget::row::with_children(buttons)
                .spacing(theme::spacing().space_xxs)
                .align_y(Alignment::Center);
            section = section.add(
                ui::item::builder(d.plan.sized_name())
                    .description(status)
                    .control(controls),
            );
        }
        if self.displays.len() > 1 {
            let start = widget::button::standard(fl!("match-by-eye"));
            let any = self.displays.iter().any(|d| self.adjustable(&d.plan.key));
            let ready = any && self.busy().is_none();
            let start = if any { start } else { grayed(start) };
            section = section.add(
                ui::item::builder(fl!("match-by-eye-title"))
                    .description(if any {
                        fl!("match-by-eye-detail")
                    } else {
                        fl!("match-by-eye-blocked")
                    })
                    .control(start.on_press_maybe(ready.then_some(Message::ByEye))),
            );
        }
        let all_set = self.displays.iter().all(|d| {
            let calibration = store::calibration_for(&d.history, self.states.get(&d.plan.key));
            calibration.is_none_or(|c| words::left_off(c).is_none())
        });
        let desktop = ui::item::builder(fl!("whole-desktop")).description(if all_set {
            fl!("whole-desktop-all")
        } else {
            fl!("whole-desktop-some")
        });
        let left = self.left_behind();
        if !left.is_empty() {
            let names: Vec<String> = left.iter().map(|(name, _)| shared::display_name(name)).collect();
            let label = match names.len() {
                1 => fl!("remove-profile-of", names = words::all_of(&names)),
                _ => fl!("remove-profiles-of", names = words::all_of(&names)),
            };
            let remove = widget::button::standard(label).on_press(Message::RemoveProfiles);
            section = section.add(ui::item::builder(fl!("wrong-colors")).control(remove));
        }
        let help = widget::button::icon(widget::icon::from_name("dialog-information-symbolic")).on_press(Message::Help);
        section = section.add(desktop.control(help));
        if self.help {
            let lines = [
                fl!("help-apps"),
                fl!("help-choose"),
                fl!("help-gimp"),
                fl!("help-cosmic"),
            ];
            let lines: Vec<Element<'_, Message>> = lines
                .iter()
                .map(|l| widget::text::caption(format!("•  {l}")).into())
                .collect();
            section = section.add(widget::column::with_children(lines).spacing(theme::spacing().space_xxxs));
        }
        section.into()
    }

    /// Monitor settings to go back to with one press.
    fn setups_section(&self) -> Element<'_, Message> {
        let idle = self.busy().is_none();
        let mut section = ui::section().title(fl!("setups"));
        let plans: Vec<&DisplayPlan> = self.displays.iter().map(|d| &d.plan).collect();
        for (i, setup) in self.setups.iter().enumerate() {
            let this = if setup.in_use(&self.states) {
                widget::text::body(fl!("in-use")).into()
            } else {
                let choose = widget::button::standard(fl!("use"));
                choose.on_press_maybe(idle.then_some(Message::UseSetup(i))).into()
            };
            let remove = widget::button::icon(widget::icon::from_name("edit-delete-symbolic"));
            let remove = widget::tooltip(
                remove.on_press_maybe(idle.then_some(Message::AskRemoveSetup(i))),
                widget::text::body(fl!("delete-this-setup")),
                widget::tooltip::Position::Top,
            );
            let controls = widget::row::with_children(vec![this, remove.into()])
                .spacing(theme::spacing().space_xxs)
                .align_y(Alignment::Center);
            section = section.add(
                ui::item::builder(shared::setup_name(&setup.name))
                    .description(words::setup(setup, &plans))
                    .control(controls),
            );
        }
        let name = self.setup_name.trim();
        let save = if self.setups.iter().any(|s| s.name == name) {
            fl!("replace")
        } else {
            fl!("save")
        };
        let ready = idle && !name.is_empty();
        let controls = widget::row::with_children(vec![
            widget::text_input(fl!("name"), self.setup_name.as_str())
                .on_input(Message::SetupName)
                .on_submit_maybe(ready.then_some(|_| Message::SaveSetup))
                .width(Length::Fixed(150.0))
                .into(),
            if ready {
                widget::button::standard(save)
            } else {
                grayed(widget::button::standard(save.clone()))
            }
            .on_press_maybe(ready.then_some(Message::SaveSetup))
            .into(),
        ]);
        let now = ui::item::builder(fl!("save-now")).description(fl!("save-now-detail"));
        section
            .add(now.control(controls.spacing(theme::spacing().space_xxs).align_y(Alignment::Center)))
            .into()
    }

    /// The "deleted" toast, over the bottom of `content`. Both layers are there with or
    /// without a toast: a change in their number would scroll the page back to the top.
    fn under_toast<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let none = widget::Space::new().width(Length::Shrink).height(Length::Shrink);
        let toast = self
            .toast
            .as_ref()
            .map_or_else(|| none.into(), |toast| self.toast(toast));
        cosmic::iced::widget::stack![content, toast].into()
    }

    fn toast<'a>(&self, toast: &'a Toast) -> Element<'a, Message> {
        let (said, back, message) = match toast {
            Toast::Deleted(said) => (said.clone(), fl!("undo"), Message::UndoRemove),
            Toast::Undone(_) => (fl!("calibration-undone"), fl!("bring-back"), Message::BringBack),
            Toast::Kept => (
                fl!("calibration-kept"),
                fl!("show-profile-in-files"),
                Message::ShowProfiles,
            ),
            Toast::ProfileRemoved => (fl!("profile-removed"), fl!("undo"), Message::UndoProfiles),
        };
        let spacing = cosmic::theme::active().cosmic().spacing;
        let buttons = widget::row::with_children(vec![
            widget::button::text(back).on_press(message).into(),
            widget::button::icon(widget::icon::from_name("window-close-symbolic"))
                .on_press(Message::CloseToast)
                .into(),
        ])
        .spacing(spacing.space_xxs)
        .align_y(Alignment::Center);
        let card = widget::container(
            widget::row::with_children(vec![widget::text::body(said).into(), buttons.into()])
                .spacing(spacing.space_s)
                .align_y(Alignment::Center),
        )
        .padding([spacing.space_xxs, spacing.space_s, spacing.space_xxs, spacing.space_m])
        .class(cosmic::theme::Container::Tooltip);
        let toast = widget::container(cosmic::iced::widget::opaque(card))
            .center_x(Length::Fill)
            .align_bottom(Length::Fill)
            .padding(spacing.space_xxs);
        toast.into()
    }

    fn needs_import(&self) -> bool {
        self.meter.as_ref().is_some_and(MeterInfo::needs_import)
    }

    fn calibrate_row(&self) -> Element<'_, Message> {
        let blocked = self.blocked();
        let needs_import = self.needs_import();
        let meter = match (&self.meter, &blocked) {
            (_, Some(why)) => why.clone(),
            (Some(_), None) if needs_import => fl!("needs-maker-file"),
            (Some(m), None) => fl!("meter-connected", name = m.name.as_str()),
            (None, None) => String::new(),
        };
        let mut row: Vec<Element<'_, Message>> = vec![widget::text::body(meter).width(Length::Fill).into()];
        let together = self.settings.matching || self.displays.len() == 1;
        if together {
            let label = match self.displays.len() {
                _ if needs_import => fl!("calibrate-without"),
                0 | 1 => fl!("calibrate"),
                2 => fl!("calibrate-both"),
                _ => fl!("calibrate-all"),
            };
            let start = if needs_import {
                widget::button::standard(label)
            } else {
                widget::button::suggested(label)
            };
            row.push(
                start
                    .on_press_maybe(blocked.is_none().then_some(Message::Calibrate(None)))
                    .into(),
            );
        }
        if !self.meter_plugged {
            let which = widget::button::link(fl!("which-ones-work")).on_press(Message::OpenLink(METERS.into()));
            row.push(which.into());
        }
        if needs_import {
            row.push(
                widget::button::suggested(fl!("choose-file"))
                    .on_press(Message::ImportData)
                    .into(),
            );
        }
        widget::row::with_children(row)
            .spacing(theme::spacing().space_xxs)
            .align_y(Alignment::Center)
            .into()
    }

    fn target_section(&self) -> Element<'_, Message> {
        let target = self.settings.target();
        let white = WHITES.iter().position(|w| *w == target.white);
        let level = target.luminance.round() as i32;
        let mut section = ui::section()
            .title(fl!("target-for", goal = words::goal_name(self.settings.goal)))
            .add(ui::item(
                fl!("white-point"),
                widget::dropdown(words::white_names(), white, Message::White),
            ))
            .add(
                ui::item::builder(shared::brightness())
                    .description(fl!("in-cd"))
                    .control(widget::spin_button(
                        level.to_string(),
                        level,
                        5,
                        40,
                        500,
                        Message::Luminance,
                    )),
            )
            .add(ui::item(
                fl!("color-range"),
                widget::text::body(match target.gamut {
                    Gamut::Native => fl!("everything-the-display-has"),
                    Gamut::Srgb => fl!("srgb-where"),
                }),
            ))
            .add(
                ui::item::builder(fl!("measurement"))
                    .description(fl!("color-patches", count = self.settings.patches()))
                    .control(widget::dropdown(
                        words::patch_names(),
                        Some(usize::from(self.settings.thorough)),
                        Message::Thorough,
                    )),
            );
        if self.settings.is_custom() {
            let title = if self.settings.default_moved_on() {
                fl!("changed-and-default-moved")
            } else {
                fl!("changed")
            };
            section = section.add(ui::item(
                title,
                widget::button::standard(fl!("use-default")).on_press(Message::DefaultTarget),
            ));
        }
        section.into()
    }

    fn measured_section(&self, index: usize) -> Element<'_, Message> {
        let d = &self.displays[index];
        let mut section = ui::section().title(shared::display_name(&d.plan.name));
        if let Some(m) = &self.meter {
            let names: Vec<String> = m.display_types.iter().map(|t| t.name.clone()).collect();
            let letter = self.meter_type_for(d, None);
            let selected = m.display_types.iter().position(|t| t.letter == letter);
            section = section.add(ui::item(
                fl!("backlight"),
                widget::dropdown(names, selected, move |i| Message::MeterType(index, i)),
            ));
        }
        let value = |name: String, text: String| ui::item(name, widget::text::body(text));
        if let Some(r) = d.history.last() {
            section = section
                .add(value(
                    fl!("white"),
                    fl!(
                        "from-target",
                        color = words::chromaticity(r.white_point()),
                        distance = format!("{:.4}", r.delta_uv)
                    ),
                ))
                .add(value(
                    shared::brightness(),
                    fl!(
                        "luminance-aimed",
                        shown = format!("{:.0}", r.white.y),
                        aimed = format!("{:.0}", r.target.luminance)
                    ),
                ))
                .add(value(
                    fl!("color-error"),
                    fl!(
                        "color-error-value",
                        average = format!("{:.1}", r.accuracy.average),
                        worst = format!("{:.1}", r.accuracy.worst)
                    ),
                ));
            if let (Some(b), Some([red, green, blue])) = (r.brightness, r.gains) {
                section = section.add(value(
                    fl!("monitor-settings"),
                    fl!(
                        "monitor-settings-value",
                        brightness = b.to_string(),
                        red = red.to_string(),
                        green = green.to_string(),
                        blue = blue.to_string()
                    ),
                ));
            }
        }
        if d.history.len() > 1 {
            let lines = d.history.iter().rev().take(8).map(|r| -> Element<'_, Message> {
                let when = words::age(r.taken_at, now());
                let told = if r.kind == Kind::Check {
                    fl!("history-check", when = when)
                } else {
                    fl!("history-calibration", when = when)
                };
                widget::row::with_children(vec![
                    widget::text::caption(told).width(Length::Fill).into(),
                    widget::text::caption(fl!("delta-e", value = format!("{:.1}", r.accuracy.average)))
                        .width(64)
                        .into(),
                    widget::text::caption(fl!("luminance", value = format!("{:.0}", r.white.y)))
                        .width(80)
                        .into(),
                ])
                .into()
            });
            let head: Element<'_, Message> = widget::text::body(fl!("history")).into();
            let rows: Vec<Element<'_, Message>> = std::iter::once(head).chain(lines).collect();
            section = section.add(widget::column::with_children(rows).spacing(theme::spacing().space_xxs));
        }
        if !d.history.is_empty() {
            section = section.add(ui::item(
                fl!("measurement-files"),
                widget::button::standard(fl!("open-folder")).on_press(Message::OpenFiles(index)),
            ));
        }
        section.into()
    }

    fn time_after_warm_up(&self) -> String {
        let Page::WarmUp(plan) = &self.page else {
            return String::new();
        };
        let displays = plan.displays.len();
        let minutes = words::minutes(session::usual_time(plan) * displays as u32);
        match displays {
            1 => fl!("then-one-display", minutes = minutes),
            2 => fl!("then-two-displays", minutes = minutes),
            _ => fl!("then-all-displays", minutes = minutes),
        }
    }

    fn warm_up(&self) -> Element<'_, Message> {
        let left = self.warm_up_left();
        let seconds = left.as_secs();
        centered(vec![
            widget::text::title2(fl!("warm-up-title")).into(),
            centered_text(fl!("warm-up-why")),
            widget::text::title1(format!("{}:{:02}", seconds / 60, seconds % 60)).into(),
            centered_text(self.time_after_warm_up()),
            bar(1.0 - left.as_secs_f32() / WARM_UP.as_secs_f32()),
        ])
    }

    fn zeroing(&self, how: &Zeroing, failed: bool) -> Element<'_, Message> {
        let mut parts = vec![self.desk(None, art::Screen::Picture)];
        parts.push(widget::text::title3(fl!("zero-title")).into());
        if failed {
            parts.push(widget::warning(fl!("zero-failed")).into());
        }
        parts.push(centered_text(match how {
            Zeroing::Dark => fl!("zero-dark"),
            Zeroing::Tile => fl!("zero-tile"),
            Zeroing::Dial => fl!("zero-dial"),
            Zeroing::Other(words) => words.clone(),
        }));
        run_page(parts)
    }

    /// Every step has the same layout, around one bar for the whole run.
    fn running(&self, display: usize, step: &Step, progress: Option<&Progress>) -> Element<'_, Message> {
        let on = self.working_on.get(display);
        let name = on.map(DisplayPlan::sized_name).unwrap_or_default();
        let screen = match step {
            Step::Place { .. } => art::Screen::Picture,
            Step::Measure { patch, .. } | Step::Verify { patch, .. } => art::Screen::Patch(*patch),
            _ => art::Screen::Patch([255; 3]),
        };
        if let Step::Zero { how, failed } = step {
            return self.zeroing(how, *failed);
        }
        let mut parts = vec![self.desk(on.map(|d| d.key.as_str()), screen)];
        if let Step::Place { trouble } = step {
            let again = matches!(trouble, Some(Trouble::Moved | Trouble::Lost | Trouble::Changed));
            let put = if again {
                fl!("put-meter-back-on", name = name.as_str())
            } else {
                fl!("put-meter-on", name = name.as_str())
            };
            parts.push(widget::text::title3(put).align_x(Alignment::Center).into());
            let wrong = trouble.map(|t| match t {
                Trouble::NotSeen => fl!("not-seen"),
                Trouble::NoMeter => fl!("no-meter"),
                Trouble::Moved => fl!("moved"),
                Trouble::Changed => fl!("still-different"),
                Trouble::Lost => fl!("lost"),
            });
            parts.extend(wrong.map(|w| widget::warning(w).into()));
            parts.push(centered_text(fl!("place-meter")));
            if !again {
                let time = words::about_minutes(self.run_time);
                parts.push(centered_text(fl!("then-start", time = time)));
            }
            return run_page(parts);
        }
        if self.working_on.len() > 1 {
            let at = fl!(
                "display-of",
                name = name.as_str(),
                at = ((display + 1) as i64),
                count = self.working_on.len()
            );
            parts.push(widget::text::caption(at).into());
        }
        let title = match step {
            Step::Place { .. } | Step::Zero { .. } | Step::Starting => fl!("getting-ready"),
            Step::Adjust => shared::adjusting(),
            Step::Guide { colors: true, .. } => fl!("adjust-controls"),
            Step::Guide { colors: false, .. } => fl!("adjust-brightness"),
            Step::Measure { .. } => fl!("measuring-colors"),
            Step::Profile => fl!("building-profile"),
            Step::Verify { .. } => fl!("checking-result"),
        };
        parts.push(widget::text::title3(title).into());
        if let Step::Guide { balance, colors } = step {
            parts.push(widget::text::title4(balance.advice(*colors)).into());
            parts.push(guide_bars(balance, *colors));
            parts.push(centered_text(if *colors {
                fl!("guide-colors")
            } else if on.is_some_and(DisplayPlan::built_in) {
                fl!("guide-keys")
            } else {
                fl!("guide-buttons")
            }));
            if !on.is_some_and(DisplayPlan::built_in) {
                parts.push(widget::warning(fl!("write-down")).into());
            }
        } else {
            let now = Instant::now();
            parts.push(bar(progress.map_or(0.0, |p| p.fraction(now))));
            parts.push(centered_text(progress.map_or(String::new(), |p| p.left_words(now))));
        }
        run_page(parts)
    }
}

fn button_row(buttons: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    widget::row::with_children(buttons)
        .spacing(theme::spacing().space_xxs)
        .into()
}

/// What can be pressed at a step of a run.
fn run_buttons<'a>(step: &Step) -> Element<'a, Message> {
    let cancel = widget::button::standard(fl!("cancel")).on_press(Message::Cancel);
    let next = |label| widget::button::suggested(label).on_press(Message::Command(Command::Continue));
    let mut row: Vec<Element<'a, Message>> = Vec::new();
    match step {
        Step::Zero { .. } => row.extend([cancel.into(), next(shared::continue_label()).into()]),
        Step::Place { trouble } => {
            let again = matches!(trouble, Some(Trouble::Moved | Trouble::Lost | Trouble::Changed));
            let changed = *trouble == Some(Trouble::Changed);
            row.push(cancel.into());
            if changed {
                let over = widget::button::standard(fl!("measure-display-again"));
                row.push(over.on_press(Message::Command(Command::StartOver)).into());
            }
            row.push(
                next(match (changed, again) {
                    (true, _) => fl!("try-again"),
                    (false, true) => shared::continue_label(),
                    (false, false) => fl!("meter-in-place"),
                })
                .into(),
            );
        }
        Step::Guide { colors, .. } => {
            row.push(cancel.into());
            if *colors {
                let none = widget::button::standard(shared::no_color_controls());
                row.push(none.on_press(Message::Command(Command::BrightnessOnly)).into());
            }
            row.push(next(shared::continue_label()).into());
        }
        _ => row.push(cancel.into()),
    }
    button_row(row)
}

/// The desk drawing at full width, with the rest in a narrow column under it.
fn run_page(mut parts: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let rest = widget::column::with_children(parts.split_off(1))
        .spacing(theme::spacing().space_s)
        .max_width(460)
        .align_x(Alignment::Center);
    parts.push(widget::container(rest).center_x(Length::Fill).into());
    widget::column::with_children(parts)
        .spacing(theme::spacing().space_m)
        .padding([theme::spacing().space_s, 0, 0, 0])
        .into()
}

/// One bar per control, full at twice the target, so on target is the middle.
fn guide_bars<'a>(b: &Balance, colors: bool) -> Element<'a, Message> {
    let rows: Vec<Element<'a, Message>> = [
        (shared::red(), b.rgb[0], 4.0),
        (shared::green(), b.rgb[1], 4.0),
        (shared::blue(), b.rgb[2], 4.0),
        (shared::brightness(), b.luminance, 1.0),
    ]
    .into_iter()
    .skip(if colors { 0 } else { 3 })
    .map(|(name, value, zoom)| {
        widget::row::with_children(vec![
            widget::text::body(name).width(96).into(),
            bar((0.5 + (value - 1.0) * zoom / 2.0) as f32),
        ])
        .spacing(theme::spacing().space_xs)
        .align_y(Alignment::Center)
        .into()
    })
    .collect();
    widget::column::with_children(rows)
        .spacing(theme::spacing().space_xs)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::Application as _;
    use meridian_core::color::D65;
    use meridian_core::ddc::PanelState;

    struct Temp(PathBuf);

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The app on simulated displays, with two setups saved and the one from before.
    fn app(test: &str) -> (App, Temp) {
        let root = std::env::temp_dir().join(format!("meridian-app-{}-{test}", std::process::id()));
        let dirs = Dirs {
            data: root.join("data"),
            profiles: root.join("icc"),
            recovery: root.join("restore"),
        };
        let state = PanelState {
            preset: 1,
            brightness: 50,
            contrast: 75,
            gains: [100; 3],
        };
        for name in [setup::BEFORE, "Day", "Night"] {
            setup::add(&dirs.data, Setup::new(name, States::from([("A".into(), state)]))).unwrap();
        }
        let (mut app, _) = App::init(Core::default(), Flags { demo: true });
        app.dirs = Some(dirs);
        app.reload_history();
        (app, Temp(root))
    }

    fn names(app: &App) -> Vec<&str> {
        app.setups.iter().map(|s| s.name.as_str()).collect()
    }

    fn kept(app: &App) -> Vec<String> {
        setup::removed(&app.dirs.as_ref().unwrap().data)
    }

    #[test]
    fn a_setup_is_deleted_at_once_and_undo_brings_back_all_of_them() {
        let (mut app, _temp) = app("undo");
        let _ = app.update(Message::AskRemoveSetup(1));
        let _ = app.update(Message::AskRemoveSetup(1));
        assert!(app.removing.is_none(), "no question");
        assert_eq!(app.toast, Some(Toast::Deleted("2 setups deleted".into())));
        assert_eq!(names(&app), [setup::BEFORE]);

        let _ = app.update(Message::UndoRemove);
        assert_eq!(names(&app), [setup::BEFORE, "Day", "Night"]);
        assert!(kept(&app).is_empty());
    }

    #[test]
    fn a_deletion_becomes_final_when_its_own_time_is_up_or_the_toast_is_closed() {
        let (mut app, _temp) = app("expiry");
        let _ = app.update(Message::AskRemoveSetup(1));
        let first = app.toast_number;
        let _ = app.update(Message::AskRemoveSetup(1));
        let _ = app.update(Message::ToastExpired(first));
        assert_eq!(kept(&app), ["Day", "Night"], "an older toast's timer is ignored");
        let _ = app.update(Message::ToastExpired(app.toast_number));
        assert!(kept(&app).is_empty());
        assert!(app.toast.is_none());

        let (mut app, _temp) = self::app("closed");
        let _ = app.update(Message::AskRemoveSetup(1));
        let _ = app.update(Message::CloseToast);
        assert!(kept(&app).is_empty());
    }

    /// The app with a result stored by an earlier run, and its displays found.
    fn waiting(test: &str) -> (App, Temp) {
        let (mut app, temp) = app(test);
        let data = app.dirs.as_ref().unwrap().data.clone();
        let built = temp.0.join("built.icc");
        std::fs::write(&built, "profile").unwrap();
        std::fs::write(built.with_extension("ti3"), "readings").unwrap();
        let display = unfinished::Display {
            key: "SIM-WIDE".into(),
            name: "Wide-gamut display".into(),
            record: words::tests::record(1, Kind::Calibration),
            state: None,
            silent: false,
        };
        unfinished::save(&data, vec![display], &[built]).unwrap();
        let _ = app.update(Message::Displays(job::find_displays(true)));
        (app, temp)
    }

    fn asked(app: &App) -> bool {
        matches!(&app.page, Page::Results(r) if r.undecided)
    }

    #[test]
    fn a_result_left_by_an_earlier_run_is_asked_about_and_escape_does_not_answer() {
        let (mut app, _temp) = waiting("asked");
        assert!(asked(&app));
        let _ = app.on_escape();
        let _ = app.update(Message::Cancel);
        assert!(asked(&app), "only Keep and Undo answer");
    }

    #[test]
    fn an_undone_result_can_be_brought_back_until_the_toast_is_gone() {
        let (mut app, _temp) = waiting("back");
        let data = app.dirs.as_ref().unwrap().data.clone();
        let _ = app.update(Message::Command(Command::Undo));
        assert!(matches!(app.page, Page::Home));
        assert_eq!(app.toast, Some(Toast::Undone("SIM-WIDE".into())));
        let _ = app.update(Message::BringBack);
        assert!(asked(&app));
        assert!(!unfinished::load(&data, "SIM-WIDE").unwrap().undone);

        let _ = app.update(Message::Command(Command::Undo));
        let _ = app.update(Message::ToastExpired(app.toast_number));
        assert!(unfinished::all(&data).is_empty());
    }

    #[test]
    fn measuring_again_starts_a_calibration_of_the_display() {
        let (mut app, _temp) = waiting("again");
        let _ = app.update(Message::MeasureAgain);
        assert!(matches!(&app.page, Page::WarmUp(plan) if plan.displays.len() == 1));
    }

    #[test]
    fn one_display_that_needs_it_is_aimed_at_what_the_other_reached() {
        let (mut app, _temp) = app("reference");
        let _ = app.update(Message::Displays(job::find_displays(true)));
        app.states.clear();
        app.setups.clear();
        let mut good = words::tests::record(now(), Kind::Calibration);
        good.white = D65.at_luminance(97.0);
        good.target.luminance = 100.0;
        app.displays[0].history = vec![good];
        let plan = app.plan(Kind::Calibration, Some(1)).unwrap();
        assert_eq!(plan.matched_to.as_deref(), Some("Wide-gamut display"));
        assert!((plan.target.luminance - 97.0).abs() < 1e-9);
        assert_eq!(plan.displays.len(), 1);
        // The good one, or a goal the other was not made for, takes nothing from the other.
        assert_eq!(app.plan(Kind::Calibration, Some(0)).unwrap().matched_to, None);
        app.settings.goal = Goal::Print;
        assert_eq!(app.plan(Kind::Calibration, Some(1)).unwrap().matched_to, None);
        app.settings.goal = Goal::Accurate;
        app.settings.matching = false;
        assert_eq!(app.plan(Kind::Calibration, Some(1)).unwrap().matched_to, None);
    }

    #[test]
    fn a_check_measures_with_the_display_type_of_the_calibration() {
        let (mut app, _temp) = app("type");
        let _ = app.update(Message::Displays(job::find_displays(true)));
        app.states.clear();
        app.meter = Some(App::simulated_meter());
        app.displays[0].history = vec![words::tests::record(now(), Kind::Calibration)];
        let used = |kind| app.plan(kind, Some(0)).unwrap().displays[0].meter_type.clone();
        assert_eq!(used(Kind::Check), "e");
        assert_eq!(used(Kind::Calibration), "b");
    }

    #[test]
    fn a_window_left_open_does_not_count_as_warm_displays() {
        for message in [Message::Calibrate(None), Message::Check(0)] {
            let (mut app, _temp) = app(&format!("warm-{}", matches!(message, Message::Check(0))));
            let _ = app.update(Message::Displays(job::find_displays(true)));
            app.warm_since = Instant::now() - 2 * WARM_UP;
            let _ = app.update(message);
            assert!(matches!(app.page, Page::WarmUp(_)));
            assert!(app.warm_up_left() > WARM_UP - Duration::from_secs(5));
        }
    }

    #[test]
    fn only_profiles_of_displays_put_back_as_they_were_are_removed() {
        let (mut app, temp) = app("left-behind");
        let data = app.dirs.as_ref().unwrap().data.clone();
        let state = |brightness| PanelState {
            preset: 5,
            brightness,
            contrast: 75,
            gains: [100; 3],
        };
        setup::remove(&data, setup::BEFORE).unwrap();
        // The second display has no color controls, so it is not in the setup.
        let before = States::from([("SIM-WIDE".into(), state(75))]);
        setup::add(&data, Setup::new(setup::BEFORE, before)).unwrap();
        let [wide, laptop] = ["SIM-WIDE", "SIM-STANDARD"].map(|key| {
            let mut r = words::tests::record(1, Kind::Calibration);
            (r.preset, r.brightness) = (Some(5), Some(40));
            r.profile = temp.0.join(format!("{key}.icc"));
            std::fs::write(&r.profile, "p").unwrap();
            store::add(&data, key, &r).unwrap();
            r.profile
        });
        let _ = app.update(Message::Displays(job::find_displays(true)));
        let _ = app.update(Message::States(States::from([("SIM-WIDE".into(), state(40))])));
        assert!(app.left_behind().is_empty(), "not put back yet");
        let _ = app.update(Message::States(States::from([("SIM-WIDE".into(), state(75))])));
        let named: Vec<String> = app.left_behind().into_iter().map(|(name, _)| name).collect();
        assert_eq!(named, ["Wide-gamut display"]);
        let _ = app.update(Message::RemoveProfiles);
        assert!(!wide.exists());
        assert!(laptop.exists());
    }

    #[test]
    fn the_second_of_two_identical_monitors_is_the_one_measured_again() {
        let (mut app, _temp) = app("twins");
        let mut found = job::find_displays(true);
        for d in &mut found {
            d.name = "Twin".into();
        }
        let second = found[1].key.clone();
        let _ = app.update(Message::Displays(found));
        let shown = vec![(
            second.clone(),
            "Twin".into(),
            words::tests::record(1, Kind::Calibration),
        )];
        app.page = Page::Results(Results::new("Calibration finished".into(), shown, true));
        let _ = app.update(Message::MeasureAgain);
        assert!(matches!(&app.page, Page::WarmUp(plan) if plan.displays.len() == 1 && plan.displays[0].key == second));
    }

    #[test]
    fn measure_again_is_forgotten_when_the_settings_could_not_be_put_back() {
        let (mut app, _temp) = app("again-failed");
        app.again = Some(None);
        app.job = Some(Job::ended(Err(anyhow::anyhow!("still has changed settings"))));
        while app.job.is_some() {
            let _ = app.follow_job();
        }
        assert_eq!(app.again, None);
    }

    #[test]
    fn a_profile_removed_before_the_app_closed_can_still_be_put_back() {
        for setup_too in [false, true] {
            let (mut app, temp) = app(&format!("reopened-profile-{setup_too}"));
            let data = app.dirs.as_ref().unwrap().data.clone();
            let profile = temp.0.join("meridian-A-1.icc");
            std::fs::write(&profile, "p").unwrap();
            store::remove_profiles(&data, std::slice::from_ref(&profile)).unwrap();
            if setup_too {
                setup::set_aside(&data, "Day").unwrap();
            }
            let _ = app.offer_removed();
            if setup_too {
                assert_eq!(app.toast, Some(Toast::Deleted("Deleted “Day”".into())));
                let _ = app.update(Message::ToastExpired(app.toast_number));
            }
            assert_eq!(app.toast, Some(Toast::ProfileRemoved), "{setup_too}");
            let _ = app.update(Message::UndoProfiles);
            assert!(profile.exists(), "{setup_too}");
        }
    }

    #[test]
    fn a_waiting_result_is_shown_once_its_display_is_connected() {
        let (mut app, _temp) = waiting("later-connected");
        app.page = Page::Home;
        let mut found = job::find_displays(true);
        found.remove(0);
        let _ = app.update(Message::Displays(found));
        assert!(!asked(&app));
        let _ = app.update(Message::Displays(job::find_displays(true)));
        assert!(asked(&app));
    }

    #[test]
    fn a_result_found_with_settings_still_changed_says_so() {
        for changed in [false, true] {
            let (mut app, _temp) = waiting(&format!("note-{changed}"));
            app.left_changed = if changed { job::find_displays(true) } else { Vec::new() };
            app.show_unfinished();
            let Page::Results(results) = &app.page else {
                panic!("no result")
            };
            assert_eq!(
                results.note.as_ref().is_some_and(|n| n.contains("still changed")),
                changed
            );
        }
    }

    #[test]
    fn a_check_without_the_profile_is_refused_before_the_meter_is_asked_for() {
        let (mut app, temp) = app("check-removed");
        let data = app.dirs.as_ref().unwrap().data.clone();
        let mut r = words::tests::record(1, Kind::Calibration);
        r.profile = temp.0.join("gone.icc");
        store::add(&data, "SIM-WIDE", &r).unwrap();
        let _ = app.update(Message::Displays(job::find_displays(true)));
        let _ = app.update(Message::Check(0));
        assert!(matches!(app.page, Page::Home));
        assert!(app.notice.as_ref().is_some_and(|n| n.contains("was removed")));
    }

    #[test]
    fn a_meter_that_never_answers_is_said_to() {
        let (mut app, _temp) = app("silent");
        app.meter = None;
        assert_eq!(app.blocked().as_deref(), Some("Getting the meter ready…"));
        app.plugged_at = Instant::now() - METER_PATIENCE;
        assert!(
            app.blocked()
                .is_some_and(|why| why.starts_with("The meter does not answer"))
        );
    }

    #[test]
    fn match_by_eye_asks_only_when_either_display_could_be_moved() {
        let state = PanelState {
            preset: 0x0C,
            brightness: 50,
            contrast: 75,
            gains: [100; 3],
        };
        for (adjustable, asks) in [(&["SIM-WIDE", "SIM-STANDARD"][..], true), (&["SIM-WIDE"][..], false)] {
            let (mut app, _temp) = app(&format!("eye-{}", adjustable.len()));
            let _ = app.update(Message::Displays(job::find_displays(true)));
            let states = adjustable.iter().map(|k| (k.to_string(), state)).collect();
            let _ = app.update(Message::States(states));
            let _ = app.update(Message::ByEye);
            assert_eq!(matches!(app.page, Page::ChooseByEye), asks, "{adjustable:?}");
            assert_eq!(matches!(app.page, Page::Comparing(_)), !asks, "{adjustable:?}");
        }
    }

    #[test]
    fn a_meter_that_stops_answering_is_said_in_plain_words() {
        for error in [
            anyhow::Error::from(MeterError::Failed("spotread ended".into())),
            AdjustError::Meter(MeterError::Failed("spotread ended".into())).into(),
        ] {
            assert!(failure(&error).starts_with("The meter stopped answering"));
        }
        let generic = "The run stopped because of an error. Start over.";
        assert_eq!(failure(&anyhow::anyhow!("targen failed: bad")), generic);
        let said = anyhow::Error::from(Plain("Desk still has changed settings".into()));
        let wrapped = said.context("while undoing");
        assert_eq!(failure(&wrapped), "Desk still has changed settings.");
        let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
        assert_eq!(
            failure(&anyhow::Error::from(full).context("could not copy")),
            "The disk is full."
        );
    }

    #[test]
    fn someone_away_is_told_when_the_meter_must_be_moved() {
        let (mut app, _temp) = app("alert");
        let _ = app.update(Message::Displays(job::find_displays(true)));
        app.working_on = app.plans();
        let place = |trouble| Step::Place { trouble };
        assert_eq!(app.alert(0, &place(None)), None);
        assert!(
            app.alert(1, &place(None))
                .is_some_and(|t| t.starts_with("Move the meter to"))
        );
        assert!(
            app.alert(0, &place(Some(Trouble::Moved)))
                .is_some_and(|t| t.starts_with("Put the meter back"))
        );
        assert_eq!(app.alert(1, &Step::Starting), None);
    }

    #[test]
    fn a_new_page_starts_at_its_top() {
        let (mut app, _temp) = app("top");
        let _ = app.update(Message::Scrolled(AbsoluteOffset { x: 0.0, y: 300.0 }));
        let _ = app.update(Message::Expert);
        assert_eq!(app.scrolled.y, 300.0, "the same page stays where it was");
        let _ = app.update(Message::ByEye);
        assert_eq!(app.scrolled.y, 0.0);
    }

    #[test]
    fn a_deletion_from_before_the_app_closed_is_offered_again() {
        let (mut app, _temp) = app("reopened");
        setup::set_aside(&app.dirs.as_ref().unwrap().data, "Day").unwrap();
        let _ = app.offer_undo();
        assert_eq!(app.toast, Some(Toast::Deleted("Deleted “Day”".into())));
    }

    #[test]
    fn the_drawer_is_beside_the_page_only_where_both_fit() {
        assert!(super::drawer_beside(880.0, 1.0));
        assert!(!super::drawer_beside(879.0, 1.0));
        assert!(!super::drawer_beside(460.0, 1.0));
        // 1100 px zoomed by 1.5 has room for 733.
        assert!(!super::drawer_beside(1100.0, 1.5));
    }

    #[test]
    fn the_setup_from_before_is_asked_about_and_escape_keeps_it() {
        let (mut app, _temp) = app("before");
        let _ = app.update(Message::AskRemoveSetup(0));
        assert_eq!(app.removing.as_deref(), Some(setup::BEFORE));
        assert_eq!(names(&app).len(), 3);
        let _ = app.on_escape();
        assert!(app.removing.is_none());
        assert_eq!(names(&app).len(), 3);

        let _ = app.update(Message::AskRemoveSetup(0));
        let _ = app.update(Message::RemoveSetup(true));
        assert_eq!(names(&app), ["Day", "Night"]);
        assert!(kept(&app).is_empty(), "this one is gone for good");
    }
}
