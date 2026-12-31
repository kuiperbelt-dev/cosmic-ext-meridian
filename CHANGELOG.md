# Meridian changelog

## 0.1.6 (2026-12-31)

- A check mark draws itself beside the result when a calibration or check comes out well.
- Uses less power while its window is open and nothing is happening.

## 0.1.5 (2026-12-30)

- Buttons and spacing follow the density set in COSMIC.
- Cancel and Start stay in view during a calibration, also in a small window.
- Problems are written to the system log.

## 0.1.4 (2026-12-27)

- Messages in plain words.
- Enter starts measuring once the meter is in place.
- In a wide window the drawing of the displays is centered, and the frame of the chosen goal fits its picture.
- Each setup is described in one line, and white squares stay visible in the light theme.
- A laptop screen is called "Built-in display", and a display without a name is named for its maker, not by a code.
- A wide-gamut display starts with the meter's PFS Backlight type, if it has one.
- When a monitor's sRGB mode keeps two whites apart, the result says so and offers Vivid for next time.
- While displays are to match, one that needs it can be calibrated alone, to what the other one reached.
- After 60 days without a calibration or check, a display is marked to be checked again. Older results show their date.
- How long a run takes is said before it starts, and a notification tells you when to move the meter and when it is done.
- The warm-up is asked about before every calibration and check, also when the app has been open a while.
- Without a meter the window says what one is, links to the ones that work, and grays out the goals.
- A meter unplugged while measuring is asked for again, and measuring goes on from there. Meter errors are in plain words.
- Each display names the goal it was calibrated for, and what calibrating would change it to.
- After Keep, a message offers to show the profile. A result has Show in Files, Copy path and Remove profile.
- After going back to how the displays were, every display says so, and their Meridian profiles can be removed.
- A result starts with each display's white before and after and what that means; the color diagram is below.
- A check says "Still accurate" or "This display has drifted", with the white then and now.
- Match by eye no longer asks which display looks right when only one can be adjusted, and is grayed out when none can.
- A meter that does not answer is said to after 20 seconds, with what to try.
- A laptop screen is only asked for its brightness, and a monitor adjusted by hand shows large words, bars and a Continue button on the colored screen.
- A Spyder without its data file asks for it first, and a result measured without it says so.
- A meter that moves during measuring is noticed: Meridian asks for it back and repeats only those colors. If the display itself has changed, it offers to measure that display again.
- A very bad result offers Measure again first.
- A finished calibration is kept until you answer: closing the window brings it back next time, or when its displays are connected again, Esc no longer undoes it, and Undo can be taken back. It is kept only with every display it covers connected.
- Keep and Undo stay in sight, and every page opens at its top.
- A display is marked calibrated only when its white and brightness came out right, and the result says why when not.
- In a wide window, About opens beside the page.
- About is a row at the end of the page.
- About says "Source code".
- A wide window shows the page a little wider.
- About has a link to send feedback.
- Meridian has a new icon. Your settings, setups, results and color profiles stay as they are.

## 0.1.3 (2026-12-25)

- Keeps running when its log cannot be written.
- The package now includes the licenses of the fonts built into it.
- The Calibrate button and the buttons of Match by eye stay in sight at any window size.
- A deleted setup can be brought back with Undo. Meridian asks only before deleting "Before calibration".
- The result of a calibration is told in plainer words.
- Save under Setups is grayed out until the setup has a name.

## 0.1.2 (2026-12-22)

- Before its first change to a monitor, Meridian saves how your displays were as a setup named "Before calibration", so you can go back.
- Meridian asks before deleting a setup.
- Warnings during a calibration show in the window.
- Space presses the focused button, as Enter does, and the chosen goal card shows keyboard focus.
- The meter button appears only once Meridian is ready for it, and goes away once pressed.
- Color profiles are listed in other apps with a readable date and time.
- The goal pictures no longer have a gray shape behind them.
- In the demo, putting settings back after an interrupted run uses the simulated displays.
- `meridian --help` lists the options, and unknown options are refused.
- About Meridian, a user manual and a man page.

## 0.1.1 (2026-12-22)

- Meridian refuses to measure while a night light or another program tints the screen.
- A calibration stops if the brightness is changed while it runs.

## 0.1.0 (2026-12-19)

- First release.
