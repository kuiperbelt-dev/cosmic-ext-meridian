<img src="https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-meridian/main/packaging/dev.kuiperbelt.Meridian.svg" alt="" width="96" align="right">

# Meridian

Display calibration with a USB colorimeter. Sets brightness and white point, makes a color profile, and matches two monitors, by eye too.

[Manual](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/docs/MANUAL.md) · [kuiperbelt.dev/meridian](https://kuiperbelt.dev/meridian/) · [What's new](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/CHANGELOG.md)

![The main window with two simulated displays](https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-meridian/main/docs/screenshots/home.png)

A colorimeter is a small sensor you lay against the screen. Meridian sets the monitor's brightness and white with it, makes a color profile, and shows you how close it got. Later it can check whether the colors have drifted.

This is an early version. So far it has been used with one meter, a Spyder 5, and two Dell monitors.

## Install

For Pop!_OS, Ubuntu 24.04 or newer, Debian 13, and Fedora 44 and 45, on 64-bit Intel and AMD processors. Meridian needs COSMIC. If it can't adjust your monitors right after installing, restart the computer once.

On Pop!_OS, Ubuntu and Debian, add my package source once, and you get updates with the rest of your system:

```sh
wget https://apt.kuiperbelt.dev/kuiperbelt-archive.deb
sudo apt install ./kuiperbelt-archive.deb
sudo apt update
sudo apt install cosmic-ext-meridian
```

After that all my apps are in COSMIC Store too.

On Fedora:

```sh
sudo curl -Lo /etc/yum.repos.d/kuiperbelt.repo \
  https://dnf.kuiperbelt.dev/kuiperbelt.repo
sudo dnf install cosmic-ext-meridian
```

To install without the package source, download the `.deb` from the [releases page](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/releases), open a terminal in that folder and run `sudo apt install ./cosmic-ext-meridian_*_amd64.deb`. The Fedora `.rpm` is on the same page.

You also need:

- a colorimeter that [ArgyllCMS](https://www.argyllcms.com/) can use over USB, to calibrate. The manual has [a list](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/docs/MANUAL.md#meters).
- a monitor with DDC/CI switched on in its own menu, so Meridian can adjust it. Without that, it tells you which buttons to press.

## First steps

1. Turn off Night Light, and let the displays be on for 15 minutes.
2. Open Meridian, pick a goal and press **Calibrate**. If you're not sure, pick Accurate.
3. Put the meter on the screen when it asks. With a Spyder 5 it takes about 10 minutes per display.
4. Look at the result, then press **Keep** or **Undo**.

How your displays were set before is saved as **Before calibration**, so you can [go back](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/docs/MANUAL.md#going-back) later too.

Without a meter, press **Match by eye…**. That needs two displays.

To look around first, run `meridian --demo`. It pretends you have two displays and a meter.

## Known limits

- Brightness and white are set in the monitor, so they apply to everything. The color profile only works in apps that use one, such as GIMP, darktable and Krita. COSMIC itself doesn't use profiles.
- Meridian doesn't set gamma. You choose that in the monitor's menu.
- A single display can't be calibrated by eye.
- No printers, scanners or HDR.
- There's no ready-made Flatpak.
- English only.

## Privacy and files

Meridian doesn't collect anything and makes no network connections.

| Where | What |
|---|---|
| `~/.config/meridian/settings.json` | Settings |
| `~/.local/share/meridian/` | Results, measurements and saved setups |
| `~/.local/share/icc/` | The color profiles |
| `~/.local/state/meridian/restore/` | Monitor settings, saved while they are being changed |

## Build it yourself

You need a current stable [Rust](https://rustup.rs) and these packages:

```sh
sudo apt install build-essential argyll pkg-config libxkbcommon-dev libwayland-dev
git clone https://github.com/kuiperbelt-dev/cosmic-ext-meridian
cd cosmic-ext-meridian
cargo build --release
target/release/meridian
```

A build of your own can't reach the monitors until you copy `packaging/60-meridian-i2c.rules` to `/etc/udev/rules.d/` and load the `i2c-dev` module. The package does both.

## Feedback and contributing

My apps don't phone home, so I only know what you tell me. What broke, what's missing, what gets on your nerves? [Send feedback](https://kuiperbelt.dev/feedback/) or open an [issue](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/issues). Tell me if you like something, too.

If you have a meter other than a Spyder 5, I'd like to hear whether it works.

If you like to tinker, it's all here. Take Meridian apart, build your own version, send me a pull request. [docs/design.md](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/docs/design.md) explains how it works inside.

## License

[GPL-3.0-or-later](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/LICENSE). [THIRD-PARTY-LICENSES.md](https://github.com/kuiperbelt-dev/cosmic-ext-meridian/blob/main/THIRD-PARTY-LICENSES.md) lists everything built into it. The ArgyllCMS tools are separate programs under the AGPL 3.

COSMIC is a trademark of System76, Inc. Meridian is an independent project and is not affiliated with or endorsed by System76.

This project was written with substantial help from AI coding tools, and reviewed and tested by a human.
