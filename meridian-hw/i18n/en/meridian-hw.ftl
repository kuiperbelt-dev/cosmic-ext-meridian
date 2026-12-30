# What this crate says itself: on the screen it covers, and in the sentences the window shows.

# Names of displays and setups that Meridian made up
built-in-display = Built-in display
display-of-maker = Display ({ $make })
sized-display = { $inches }-inch { $name }
setup-before = Before calibration

# The covered screen
looking-for-meter = Looking for the meter
adjusting = Adjusting brightness and color
measuring = Measuring
checking = Checking
esc-stops = Esc stops
esc-stops-restores = Esc stops and puts your settings back
enter-continues = Enter continues. Esc stops
click-for-keyboard = Click here to use the keyboard: { $detail }
caption-join = { $first }. { $second }
red = Red
green = Green
blue = Blue
brightness = Brightness
continue = Continue
no-color-controls = No color controls

# What to turn on a monitor
raise-brightness = Raise the brightness
lower-brightness = Lower the brightness
lower-red = Lower red a little
lower-green = Lower green a little
lower-blue = Lower blue a little
on-target = On target
on-target-continue = On target. Press Continue
raise-brightness-keys = Raise the brightness with its keys
lower-brightness-keys = Lower the brightness with its keys

# Time left
less-than-a-minute-left = Less than a minute left
minutes-left = { $minutes ->
    [one] About { $minutes } minute left
   *[other] About { $minutes } minutes left
}

# Problems
tinted = { $name } is tinted by Night Light or another color tool. Turn it off to measure.
tint-unknown = Could not check whether { $name } is tinted by Night Light or another color tool. Measuring anyway; the result is wrong if one is on.
brightness-changed = The brightness of { $name } changed from { $was } to { $now } during the run. The brightness keys or a brightness applet most likely did it. Leave them alone while measuring.
saved-settings-unreadable = the saved settings of { $name } cannot be read
kept-but-offers-undo = the result was kept, but Meridian will offer to undo it at the next start
still-changed = { $name } still has changed settings
not-calibrated-yet-error = this display has not been calibrated yet
result-not-stored = the result could not be stored
match-not-saved = the match could not be saved
settings-not-saved = the settings of { $name } could not be saved
not-connected = { $name } is not connected
cannot-be-adjusted = { $name } cannot be adjusted from the computer
did-not-take = { $name } did not take the settings
none-connected = none of the displays in “{ $setup }” is connected
result-gone = the result is no longer there
connect-first = Connect the { $name } first. The result includes it.
did-not-answer-measured = The { $name } did not answer when it was measured. Undo, then calibrate it again.

# The setup from before
before-unreadable = “{ $setup }” was not saved: your setups cannot be read ({ $why }).
before-not-written = “{ $setup }” was not saved: { $why }.
before-silent = The settings of the { $names } could not be read, so they are not in “{ $setup }”.
names-and-the = { $first } and the { $second }

# The maker's data for the meter
part-missing = A part is missing. Install Meridian again.
disk-full = The disk is full.
no-meter-data = This file holds no data for the meter.
