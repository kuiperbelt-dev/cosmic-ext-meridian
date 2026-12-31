//! The results page: how the displays came out, in pictures and plain words.

use std::time::Instant;

use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::image::Handle;
use cosmic::widget::{self, settings as ui};
use cosmic::{Element, theme};
use cosmic_ext_parts::motion::{self, CheckLook, Done};
use meridian_core::goal::Goal;
use meridian_hw::session::Command;
use meridian_hw::store::{Kind, Record};

use crate::picture::{self, Line};
use crate::{Message, words};

/// Measurements to look at, each with its display's name.
pub struct Results {
    title: String,
    shown: Vec<(String, Record)>,
    /// Each shown display's key, which tells identical monitors apart.
    keys: Vec<String>,
    /// What every display shown can do, in one diagram.
    ranges: Option<Handle>,
    /// They were just made, and the user is to keep or undo them.
    pub undecided: bool,
    /// Whether each display's profile is in the folder apps read.
    installed: Vec<bool>,
    /// What Keep does, where the measuring is long over.
    pub note: Option<String>,
    /// When a run that came out well ended; its check mark draws itself from then on.
    done: Option<Instant>,
    /// A sample of each display's line, then of sRGB's.
    legends: Vec<Handle>,
}

impl Results {
    /// The profile of one display of the result, where it is installed.
    pub fn profile(&self, at: usize) -> Option<&std::path::Path> {
        let installed = self.installed.get(at).copied().unwrap_or(false);
        installed
            .then(|| self.shown.get(at))
            .flatten()
            .map(|(_, r)| r.profile.as_path())
    }

    /// Looks again for the profiles.
    pub fn look_for_profiles(&mut self) {
        self.installed = self.shown.iter().map(|(_, r)| r.profile.exists()).collect();
    }

    /// The display's key, when the result is about one only.
    pub fn only(&self) -> Option<&str> {
        match self.keys.as_slice() {
            [key] => Some(key),
            _ => None,
        }
    }

    /// `shown` holds each display's key, name and measurements.
    pub fn new(title: String, shown: Vec<(String, String, Record)>, undecided: bool) -> Self {
        let keys = shown.iter().map(|(key, ..)| key.clone()).collect();
        let shown: Vec<(String, Record)> = shown.into_iter().map(|(_, name, r)| (name, r)).collect();
        let triangles: Vec<_> = shown
            .iter()
            .enumerate()
            .filter_map(|(i, (_, r))| Some((Line::Display(i), picture::range_of(r)?)))
            .collect();
        Self {
            title,
            ranges: (!triangles.is_empty()).then(|| picture::ranges(&triangles)),
            legends: (0..shown.len())
                .map(Line::Display)
                .chain([Line::Srgb])
                .map(picture::legend)
                .collect(),
            installed: shown.iter().map(|(_, r)| r.profile.exists()).collect(),
            shown,
            keys,
            undecided,
            note: None,
            done: None,
        }
    }

    /// Marks these as just measured, which puts a check beside the title if they came out well.
    pub fn just_made(mut self) -> Self {
        let good = |r: &Record| !drifted(r) && !r.very_bad() && r.accuracy.is_good();
        if !self.shown.is_empty() && self.shown.iter().all(|(_, r)| good(r)) {
            self.done = Some(Instant::now());
        }
        self
    }
}

/// The check mark beside the title of a run that came out well.
fn done_mark<'a>(since: Instant) -> Element<'a, Message> {
    let theme = theme::active();
    let c = theme.cosmic();
    let look = CheckLook {
        ring: c.success_color().into(),
        fill: c.success_color().into(),
        mark: c.on_success_color().into(),
        ring_width: 2.0,
    };
    motion::check(24.0, look, Some(Done::Now(since)))
}

/// A check that found the display changed since its calibration.
fn drifted(r: &Record) -> bool {
    r.kind == Kind::Check && r.before.is_some_and(|then| !words::agrees(r, then))
}

/// The row that stays in sight under the results.
pub fn buttons(results: &Results) -> Element<'_, Message> {
    let answer = |command| Message::Command(command);
    let mut row: Vec<Element<'_, Message>> = Vec::new();
    if results.undecided {
        let undo = widget::button::standard(fl!("undo")).on_press(answer(Command::Undo));
        row.push(undo.into());
        row.push(widget::space::horizontal().into());
        let keep = answer(Command::Keep);
        if results.shown.iter().any(|(_, r)| r.very_bad()) {
            row.push(widget::button::standard(fl!("keep-anyway")).on_press(keep).into());
            let again = widget::button::suggested(fl!("measure-again"));
            row.push(again.on_press(Message::MeasureAgain).into());
        } else {
            row.push(widget::button::suggested(fl!("keep")).on_press(keep).into());
        }
    } else {
        row.push(widget::space::horizontal().into());
        if results.shown.iter().any(|(_, r)| drifted(r)) {
            row.push(widget::button::standard(fl!("done")).on_press(Message::Dismiss).into());
            let again = widget::button::suggested(fl!("calibrate-again"));
            row.push(again.on_press(Message::CalibrateAgain).into());
        } else {
            row.push(widget::button::suggested(fl!("done")).on_press(Message::Dismiss).into());
        }
    }
    widget::row::with_children(row)
        .spacing(theme::spacing().space_xxs)
        .into()
}

/// `picked` is the goal chosen in the window now.
pub fn view(results: &Results, expert: bool, picked: Goal) -> Element<'_, Message> {
    // A check of one display answers in its title.
    let title = match results.shown.as_slice() {
        [(_, r)] if r.kind == Kind::Check && !results.undecided => {
            if drifted(r) {
                fl!("drifted-title")
            } else {
                fl!("still-accurate-title")
            }
        }
        _ => results.title.clone(),
    };
    let title: Element<'_, Message> = widget::text::title3(title).into();
    let head = match results.done {
        Some(since) => widget::row::with_children(vec![done_mark(since), title])
            .spacing(theme::spacing().space_xs)
            .align_y(Alignment::Center)
            .into(),
        None => title,
    };
    let mut page: Vec<Element<'_, Message>> = vec![head];
    page.extend(results.note.as_deref().map(|n| widget::text::body(n).into()));
    // The answer first: each display in a few words, before and after beside them.
    let mut answers = ui::section();
    for (name, r) in &results.shown {
        answers = answers.add(answer_row(name, r));
    }
    if let [(_, a), (_, b)] = results.shown.as_slice()
        && !a.matched_with.is_empty()
    {
        let mut told = words::match_words(a, b);
        let mut offer: Element<'_, Message> = widget::Space::new().into();
        if words::held_by_srgb(a, b) {
            if picked == Goal::Vivid {
                told = fl!("vivid-picked", told = told);
            } else {
                let vivid = Goal::ALL.iter().position(|g| *g == Goal::Vivid).unwrap_or(0);
                offer = widget::button::standard(fl!("use-vivid"))
                    .on_press(Message::Goal(vivid))
                    .into();
                told = fl!("vivid-better", told = told);
            }
        }
        let side_by_side = ui::item::builder(fl!("side-by-side")).description(told);
        answers = answers.add(side_by_side.control(offer));
    }
    page.push(answers.into());
    for (at, (name, r)) in results.shown.iter().enumerate() {
        if !results.undecided && results.profile(at).is_some() {
            page.push(profile_section(at, name, r));
        }
    }
    let shown = results.shown.iter();
    page.extend(shown.map(|(name, r)| colors_section(name, r, expert)));
    if let Some(ranges) = &results.ranges {
        page.push(range_section(ranges, results));
    }
    ui::view_column(page).spacing(theme::spacing().space_m).into()
}

/// One display's white before and after, beside what that means.
fn answer_row<'a>(name: &'a str, r: &'a Record) -> Element<'a, Message> {
    let check = r.kind == Kind::Check;
    let look = |label: String, white| -> Element<'a, Message> {
        widget::column::with_children(vec![
            widget::text::caption(label).into(),
            swatch(words::swatch(white, &r.target)),
        ])
        .spacing(theme::spacing().space_xxxs)
        .align_x(Alignment::Center)
        .into()
    };
    let mut whites: Vec<Element<'a, Message>> = Vec::new();
    if let Some(before) = r.before {
        let label = if check { fl!("at-calibration") } else { fl!("before") };
        whites.push(look(label, before));
    }
    let label = if check { fl!("now") } else { fl!("after") };
    whites.push(look(label, r.white));
    let mut told = vec![widget::text::heading(meridian_hw::words::display_name(name)).into()];
    let mut say = |text: String| told.push(widget::text::body(text).into());
    say(words::white_told(r));
    say(words::brightness_told(r));
    if let Some(why) = words::why_off(r) {
        say(why);
    }
    if r.generic_meter {
        say(fl!("no-spyder-data"));
    }
    if !r.accuracy.is_good() {
        say(fl!("some-colors-off"));
    }
    widget::row::with_children(vec![
        widget::row::with_children(whites)
            .spacing(theme::spacing().space_xxs)
            .into(),
        widget::column::with_children(told)
            .spacing(theme::spacing().space_xxxs)
            .width(Length::Fill)
            .into(),
    ])
    .spacing(theme::spacing().space_s)
    .align_y(Alignment::Center)
    .into()
}

/// What apps list one display's profile as, and what can be done with it.
fn profile_section<'a>(at: usize, name: &str, r: &Record) -> Element<'a, Message> {
    let title = meridian_hw::session::profile_title(name, r.taken_at, jiff::tz::TimeZone::system());
    let button = |label: String, message| widget::button::standard(label).on_press(message).into();
    let buttons: Vec<Element<'a, Message>> = vec![
        button(fl!("show-in-files"), Message::ShowProfiles),
        button(fl!("copy-path"), Message::CopyProfilePath(at)),
        button(fl!("remove-profile"), Message::RemoveProfile(at)),
    ];
    ui::section()
        .add(widget::text::body(fl!("profile-title", title = title)))
        .add(
            widget::container(widget::row::with_children(buttons).spacing(theme::spacing().space_xxs))
                .align_right(Length::Fill),
        )
        .into()
}

/// The colors that were checked on one display.
fn colors_section<'a>(name: &'a str, r: &'a Record, expert: bool) -> Element<'a, Message> {
    let accuracy = if r.accuracy.is_good() {
        fl!("colors-accurate")
    } else {
        fl!("colors-off")
    };
    let mut colors: Vec<Element<'_, Message>> = vec![widget::text::body(accuracy).into()];
    if !r.checked.is_empty() {
        let chips = r.checked.iter().map(|c| {
            let halves = words::chip(c.wanted, c.measured, r.white_point()).map(half_chip);
            let mut chip: Vec<Element<'_, Message>> = vec![widget::row::with_children(Vec::from(halves)).into()];
            if expert {
                chip.push(widget::text::caption(format!("{:.1}", c.delta_e)).into());
            }
            widget::column::with_children(chip).align_x(Alignment::Center).into()
        });
        colors.push(
            widget::flex_row(chips.collect())
                .row_spacing(theme::spacing().space_xxs)
                .column_spacing(theme::spacing().space_xxs)
                .into(),
        );
        colors.push(
            widget::text::caption(if expert {
                fl!("chips-expert")
            } else {
                fl!("chips-plain")
            })
            .into(),
        );
    }
    ui::section()
        .title(meridian_hw::words::display_name(name))
        .add(
            widget::column::with_children(colors)
                .spacing(theme::spacing().space_xs)
                .width(Length::Fill),
        )
        .into()
}

fn swatch<'a>(rgb: [f32; 3]) -> Element<'a, Message> {
    widget::container(widget::Space::new().width(72).height(44))
        .class(theme::Container::custom(move |theme| widget::container::Style {
            background: Some(Color::from_rgb(rgb[0], rgb[1], rgb[2]).into()),
            // A white square stays visible on a white card.
            border: cosmic::iced::Border {
                width: 1.0,
                color: theme.cosmic().palette.neutral_5.into(),
                radius: 6.0.into(),
            },
            ..Default::default()
        }))
        .into()
}

fn half_chip<'a>(rgb: [f32; 3]) -> Element<'a, Message> {
    widget::container(widget::Space::new().width(34).height(36))
        .class(theme::Container::custom(move |_| widget::container::Style {
            background: Some(Color::from_rgb(rgb[0], rgb[1], rgb[2]).into()),
            ..Default::default()
        }))
        .into()
}

/// The colors each display can show, against everything the eye sees.
fn range_section<'a>(ranges: &Handle, results: &'a Results) -> Element<'a, Message> {
    let key = |legend: &Handle, title: String, detail: String| -> Element<'a, Message> {
        widget::row::with_children(vec![
            widget::image(legend.clone()).width(28).height(14).into(),
            widget::column::with_children(vec![
                widget::text::body(title).into(),
                widget::text::caption(detail).into(),
            ])
            .into(),
        ])
        .spacing(theme::spacing().space_xs)
        .into()
    };
    let mut keys: Vec<Element<'_, Message>> = Vec::new();
    for ((name, r), legend) in results.shown.iter().zip(&results.legends) {
        if let Some(range) = picture::range_of(r) {
            let name = meridian_hw::words::display_name(name);
            keys.push(key(legend, name, words::range_words(&range)));
        }
    }
    if let Some(legend) = results.legends.last() {
        keys.push(key(legend, fl!("srgb"), fl!("srgb-detail")));
    }
    keys.push(widget::text::caption(fl!("range-explained")).into());
    let picture = widget::image(ranges.clone())
        .width(picture::WIDTH)
        .height(picture::HEIGHT);
    let row = widget::row::with_children(vec![
        picture.into(),
        widget::column::with_children(keys)
            .spacing(theme::spacing().space_xs)
            .width(Length::Fill)
            .into(),
    ])
    .spacing(theme::spacing().space_s)
    .align_y(Alignment::Center);
    ui::section().title(fl!("color-range")).add(row).into()
}
