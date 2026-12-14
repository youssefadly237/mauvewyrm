# Mauvewyrm

<!-- markdownlint-disable MD028 -->

This is a personal project, I am not planning to add more hardware, simply
because I don't own it, but contributions are welcome

> [!IMPORTANT]
> This is an unofficial, independent project and is not affiliated with,
> endorsed by, or connected to Redragon in any way.

> [!WARNING]
> **Use at your own risk.** This software is provided "as is" without warranty
> of any kind. The author is not responsible for any damages, data loss, or
> issues resulting from its use.

> [!NOTE]
> The previous warning said use at your own risk, and yes it is true, you use it
> at your own risk, there is nothing I can do, but I take caution around
> bricking other close VID/PID, and I use it on my own hardware and it is
> smooth, so it is more of a routine warning than the app being broken

> [!NOTE]
> Parts of this project were generated or assisted by AI tools, in un-orthodox
> way, dw I will be cleaning them later, I am just iterating fast rn, so I may
> refactor the code heavily. More docs and guides will be available later too.
> (my definition of un-orthodox is a bit different, it is already clean for most
> eyes)

## Installation

The app should works on Linux, Windows and macOS (untested), no binaries for now
but you can install directly from source

```bash
cargo install --git https://github.com/youssefadly237/mauvewyrm
```

If you don't have cargo installed or you don't understand what is going in here
just copy the link of the repo to any AI model and it will guide you through
process.

### Linux build dependencies

Debian and Ubuntu:

```bash
sudo apt install build-essential \
                 pkg-config \
                 libudev-dev \
                 libasound2-dev \
                 libpipewire-0.3-dev \
                 libgtk-3-dev \
                 libxkbcommon-x11-dev
```

Other distros: install the equivalents (GTK 3, xkbcommon-x11, ALSA, PipeWire,
libudev, and pkg-config development packages).

### Linux device permissions

If you get
`Failed to open a device with path '/dev/hidrawN': Permission denied`, add a
udev rule for the keyboard, then replug it:

```bash
printf '%s\n' 'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", '\
'ATTRS{idVendor}=="258a", ATTRS{idProduct}=="010c", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/70-mauvewyrm.rules
printf '%s\n' 'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", '\
'ATTRS{idVendor}=="3554", ATTRS{idProduct}=="fa09", TAG+="uaccess"' \
  | sudo tee -a /etc/udev/rules.d/70-mauvewyrm.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

## Supported hardware

### K681

Music effects are computed on the host and streamed to the keyboard as color
frames, so this client is not limited to the stock effects: custom
visualizations (or even games rendered on the key grid) can be streamed the same
way.

The original software also, for some reason, ignored some capability that the
keyboard is clearly capable of: stock mouse clicks and scroll/tilt by one step
were there, but custom step amounts, cursor moves, and horizontal scroll in
macros were not, so those were implemented too.

Currently supported:

- Key mapping
- Macros
- Music-reactive lighting
- Games & performance mode
  - Reflex Tap [showcase](https://www.youtube.com/watch?v=ZxGxafmAC5Y)
  - more coming soon
- Device settings
- Profiles (a bit rough rn needs cleaning + persistence)
- Wired and 2.4G connections

Bluetooth does not work due to a firmware limitation

### M725 (not yet)

## License

MIT
