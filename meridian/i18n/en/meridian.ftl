# Goals
goal-vivid = Vivid
goal-accurate = Accurate
goal-photo = Photo editing
goal-print = Print matching
goal-vivid-detail = Bright, with every color the display can show
goal-accurate-detail = Colors as the web and most apps intend them
goal-photo-detail = Full color range with a detailed profile, for photo apps
goal-print-detail = Warmer and dimmer, like paper under a viewing lamp

# White points and measurement kinds
white-d50 = D50, warm, for print
white-d55 = D55
white-d65 = D65, standard
white-d75 = D75, cool
patches-fast = Fast
patches-thorough = Thorough

# How a brightness compares with the goal's own
brightness-standard = Standard for this goal
brightness-brighter = { $percent }% brighter than standard
brightness-dimmer = { $percent }% dimmer than standard
brightness-next = { $brightness }, from the next calibration on

# How long ago
age-just-now = just now
age-minutes = { $count ->
    [one] { $count } minute ago
   *[other] { $count } minutes ago
}
age-hours = { $count ->
    [one] { $count } hour ago
   *[other] { $count } hours ago
}
age-days = { $count ->
    [one] { $count } day ago
   *[other] { $count } days ago
}

# What a setup does
setup-not-connected = Its displays are not connected
list-comma = { $first }, { $second }
list-and = { $first } and { $second }
setup-levels = Brightness { $levels }
setup-levels-srgb = Brightness { $levels }, sRGB mode

# The state of a display
off-white = White is still off
off-brightness = Brightness is still off
off-both = White and brightness are still off
about-a-minute = { $minutes ->
    [one] About a minute
   *[other] About { $minutes } minutes
}
cannot-adjust = This display can't be adjusted from the computer.
cannot-adjust-white = This display can't be adjusted from the computer. Apps that use the profile correct its white.
srgb-own-white = The monitor's sRGB mode sets its own white.
as-close-as-it-gets = This is as close as this monitor gets.
# $tint is one of red, green, blue, cyan, magenta, yellow.
white-neutral-was = White is neutral now. It was { $tint ->
    [red] red
    [green] green
    [blue] blue
    [cyan] cyan
    [magenta] magenta
   *[yellow] yellow
}.
white-neutral = White is neutral.
white-still-clearly = White is still clearly { $tint ->
    [red] red
    [green] green
    [blue] blue
    [cyan] cyan
    [magenta] magenta
   *[yellow] yellow
}.
white-still-slightly = White is still slightly { $tint ->
    [red] red
    [green] green
    [blue] blue
    [cyan] cyan
    [magenta] magenta
   *[yellow] yellow
}.
brightness-as-aimed = Brightness as aimed for.
brighter-than-aimed = Brighter than aimed for: { $shown } cd/m², not { $aimed }.
dimmer-than-aimed = Dimmer than aimed for: { $shown } cd/m², not { $aimed }.
status-check-again = { $status }. Check it again
status-change-goal = { $status }. Calibrate to change to { $goal }
matched-by-eye-with = matched by eye with the { $beside }, { $when }
brightness-set-by-eye = brightness set by eye, { $when }
not-calibrated-set-to = Not calibrated, set to “{ $setup }”
not-calibrated-matched = Not calibrated, { $matched }
not-calibrated-yet = Not calibrated yet
not-calibrated-back = Not calibrated, back to how it was before
calibrated-for = Calibrated for { $goal }, { $when }
profile-made-for = Profile made for { $goal }, { $when }
calibrated-other-mode = { $calibrated }, but the monitor is now in another color mode
calibrated-now-set-to = { $calibrated }, now set to “{ $setup }”
calibrated-settings-changed = { $calibrated }, but the monitor's settings have changed since
calibrated-then-matched = { $calibrated }, then { $matched }
calibrated-but-off = { $calibrated }. { $off }
calibrated-still-accurate = { $calibrated }, still accurate when checked { $checked }
drifted-when-checked = Drifted when checked { $checked }. Calibrate it again.
calibrated-matched-with = { $calibrated }, matched with { $names }
calibrated-matched-with-as-seen = { $calibrated }, matched with { $names } as you saw it
range-wider = { $covers }% of sRGB, and { $wider }% wider
range-covers = { $covers }% of sRGB
matched-as-seen = Set to what looked the same to you when you matched them by eye. The readings differ on purpose.
brightness-matches = Brightness matches
brightness-differs = Brightness differs by { $percent }%
white-matches = White matches
white-nearly-matches = White nearly matches
white-slightly-different = White is slightly different
white-different = White is different
side-by-side-result = { $brightness }. { $white }.
chromaticity = x { $x }, y { $y }

# Problems
disk-not-allowed = Meridian is not allowed to use that file.
two-sentences = { $what } { $why }
meter-stopped = The meter stopped answering. Unplug it, plug it in again and start over.
run-stopped = The run stopped because of an error. Start over.
run-stopped-settings-back = The run stopped because of an error. Start over. Your monitor settings are as they were.
argyll-missing = Measuring needs one more part. Install the “argyll” package, then open Meridian again.
meter-not-looked-for = The meter could not be looked for.
setups-not-read = Your setups could not be read.
setups-not-saved = Your setups could not be saved.
choices-not-saved = Your choices could not be saved.
choices-not-read = Your saved choices could not be read.
changes-not-saved = Your changes could not be saved.
profile-not-removed = The profile could not be removed.
profile-not-put-back = The profile could not be put back.
link-not-opened = The link could not be opened.
folder-not-opened = The folder could not be opened.
settings-not-kept = The settings could not be kept.
not-all-put-back = Not everything could be put back.
setup-not-used = The setup could not be used.
result-not-kept = The result could not be kept.
home-not-found = Your home folder was not found.
nothing-imported = Nothing was imported. { $why }

# What happened
settings-unchanged = Your settings are as they were.
stopped-by-hand = Stopped. What you changed on the monitor yourself may still be changed.
stopped-unchanged = Stopped. Your settings are as they were.
settings-back = Your monitor settings are back as they were.
data-imported = Spyder data imported.
nothing-to-save = No display could be read, so there is nothing to save.
did-not-answer = { $names } did not answer, so its settings were not saved.
profile-was-removed = The profile of the { $name } was removed. Calibrate it again to check it.

# Waiting
installing-profile = Installing the profile
putting-back = Putting your settings back
saving-match = Saving the match
ending = { $what }…

# Results
calibration-finished = Calibration finished
check-finished = Check finished
last-results = Last results
still-changed-note = Your settings are still changed. Keep applies this result.
as-before-note = Your settings are as before. Keep applies this result.
drifted-title = This display has drifted
still-accurate-title = Still accurate
undo = Undo
keep = Keep
keep-anyway = Keep anyway
measure-again = Measure again
done = Done
calibrate-again = Calibrate again
vivid-picked = { $told } Vivid is picked for the next calibration.
use-vivid = Use Vivid
vivid-better = { $told } Vivid matches better.
side-by-side = Side by side
before = Before
after = After
at-calibration = At calibration
now = Now
no-spyder-data = Measured without Spyder data. White may be off.
some-colors-off = Some colors are still visibly off.
show-in-files = Show in Files
copy-path = Copy path
remove-profile = Remove profile
profile-title = Profile: { $title }
colors-accurate = Colors are accurate in apps that use the profile
colors-off = Some colors are still visibly off
chips-expert = Left half: color aimed for. Right half: color measured. Below: the difference (ΔE).
chips-plain = Left half: color aimed for. Right half: color measured. They should look like one.
srgb = sRGB
srgb-detail = What most pictures and sites are made for
range-explained = The lit part is what your screen can show. The rest is what the eye can see.
color-range = Color range

# Toasts
setup-deleted = Deleted “{ $name }”
setups-deleted = { $count ->
    [one] { $count } setup deleted
   *[other] { $count } setups deleted
}
calibration-undone = Calibration undone
bring-back = Bring back
calibration-kept = Calibration kept
show-profile-in-files = Show profile in Files
profile-removed = Profile removed

# Setups and warnings
setups = Setups
in-use = In use
use = Use
delete-this-setup = Delete this setup
replace = Replace
save = Save
name = Name
save-now = Save how the displays are set now
save-now-detail = Brightness and color, to come back to later
delete-question = Delete “{ $name }”?
delete-before-body = This is how your displays were before Meridian. It cannot be brought back.
delete = Delete
cancel = Cancel

# Home page
calibrate-for = Calibrate for
brightness = Brightness
match-displays = Make my displays match
match-vivid-note = Brightness and white will match. The display with more color will stay more vivid.
follow-by-eye = Follow my match by eye
follow-by-eye-detail = Calibrating aims at what looked the same to you, not at equal readings.
displays = Displays
looking-for-displays = Looking for displays…
results = Results
check = Check
calibrate = Calibrate…
match-by-eye = Match by eye…
match-by-eye-title = Still look different, or no meter?
match-by-eye-detail = Adjust one display until it looks like the other.
match-by-eye-blocked = These displays can’t be adjusted from the computer. Look for “DDC/CI” in the monitor’s own menu and turn it on.
whole-desktop = Colors on the whole desktop
whole-desktop-all = White and brightness apply everywhere. The color profile applies in apps that use one.
whole-desktop-some = The color profile applies in apps that use one.
remove-profile-of = Remove profile of { $names }
remove-profiles-of = Remove profiles of { $names }
wrong-colors = Apps still using the Meridian profile will show wrong colors
help-apps = Apps that use profiles include GIMP, darktable and Krita.
help-choose = In those apps, choose the Meridian profile for each display.
help-gimp = GIMP: Edit, Preferences, Color Management.
help-cosmic = COSMIC does not apply profiles to other windows yet.
needs-maker-file = Your Spyder needs a file from its installer to measure accurately
meter-connected = { $name } is connected
calibrate-without = Calibrate without it…
calibrate-both = Calibrate both displays…
calibrate-all = Calibrate all displays…
which-ones-work = Which ones work
choose-file = Choose file…
choose-installer = Choose the installer that came with your Spyder
meter-simulated = Simulated meter
interrupted = Interrupted calibration
keep-current = Keep current settings
put-back = Put settings back
hide-expert = Hide expert details
expert = Expert details
putting-back-now = Putting your settings back…
setting-up = Setting up the displays…
put-back-first = Put your settings back first.
no-display = No display was found.
needs-colorimeter = Needs a colorimeter, a small sensor you put on the screen.
meter-getting-ready = Getting the meter ready…
meter-silent = The meter does not answer. Unplug it and plug it in again, or restart the computer.

# Expert details
target-for = Target for { $goal }
white-point = White point
in-cd = In cd/m²
everything-the-display-has = Everything the display has
srgb-where = sRGB, where the monitor has that mode
measurement = Measurement
color-patches = { $count ->
    [one] { $count } color patches
   *[other] { $count } color patches
}
changed-and-default-moved = You changed these numbers, and the default has changed since
changed = You changed these numbers
use-default = Use default
backlight = Backlight
white = White
from-target = { $color }, { $distance } from target
luminance-aimed = { $shown } cd/m², aimed for { $aimed }
color-error = Color error (ΔE2000)
color-error-value = { $average } average, { $worst } worst
monitor-settings = Monitor settings
monitor-settings-value = Brightness { $brightness }, gains { $red }/{ $green }/{ $blue }
history-check = Check, { $when }
history-calibration = Calibration, { $when }
history = History
delta-e = ΔE { $value }
luminance = { $value } cd/m²
measurement-files = Measurement files
open-folder = Open folder

# Steps of a run
then-one-display = Then { $minutes ->
    [one] about a minute
   *[other] about { $minutes } minutes
}.
then-two-displays = Then { $minutes ->
    [one] about a minute
   *[other] about { $minutes } minutes
} for both displays.
then-all-displays = Then { $minutes ->
    [one] about a minute
   *[other] about { $minutes } minutes
} for all displays.
warm-up-title = Let your displays warm up
warm-up-why = Colors shift for the first 15 minutes after a display turns on.
have-been-on = They have been on for a while
zero-title = Zero the meter first
zero-failed = That did not work. Check the meter and try again.
zero-dark = Put its cap on, or set it on its base. No light should reach it.
zero-tile = Set it on its own white tile.
zero-dial = Turn its dial to the calibration mark.
put-meter-on = Put the meter on the { $name }
put-meter-back-on = Put the meter back on the { $name }
white-changed-on = White has changed on the { $name }
move-meter-to = Move the meter to the { $name }
not-seen = The meter did not see this display. Check that it is on this one, facing the glass.
no-meter = The meter did not answer. Check that it is plugged in.
moved = White has changed: the meter moved, or the display did.
still-different = White is still different with the meter back. Try again, or measure this display again.
lost = The meter was disconnected. Plug it in, put it back, then continue.
place-meter = Near the middle, flat against the glass. Tilt the screen back a little so the meter rests on it.
then-start = Then press Start. The screen will fill with changing colors. { $time } for this display.
display-of = { $name }, display { $at } of { $count }
getting-ready = Getting the meter ready
adjust-controls = Adjust the monitor's own controls
adjust-brightness = Adjust the brightness
measuring-colors = Measuring colors
building-profile = Building the color profile
checking-result = Checking the result
guide-colors = Use the buttons on the monitor. Center every bar, then continue.
guide-keys = Use the brightness keys until the bar is in the middle, then continue.
guide-buttons = Use the monitor's buttons until the bar is in the middle, then continue.
write-down = Write down the monitor's settings first. Meridian can't put them back.
measure-display-again = Measure this display again
try-again = Try again
meter-in-place = The meter is in place. Start
which-looks-right = Which display looks right to you?
adjust-other = You will adjust the other one until it looks the same.

# Matching by eye
looks-right = This one looks right. Match the other one to it.
getting-display-ready = Getting the display ready…
show-white = White
show-gray = Gray
show-photo = Photo
make-look-like = Make this look like the { $name }
cooler = Cooler
warmer = Warmer
pinker = Pinker
greener = Greener
dimmer = Dimmer
brighter = Brighter
both-displays = Both displays
look-back-and-forth = Look back and forth. Get the white right first, then check the photo.
srgb-fixed = This display is in its sRGB mode, which fixes its color. To match color, undo and choose this one as the one that looks right.
start-over = Start over
next-display = Next display
they-match = They match. Keep
open-same-page = Open the same white page or photo on both displays to compare them.

# About
about-app = About { $name }…
about-comment = Calibrate and match your displays
source-code = Source code
send-feedback = Send feedback
