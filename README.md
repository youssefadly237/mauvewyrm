# Mauvewyrm

This is a personal project, I am not planning to add more hardware, simply
because I don't own it, but contributions are welcome

## Supported hardware

- K681
- M725

## Known issues

- **GPUI Wayland freeze**: on some Wayland compositors, the window can remain
  unresponsive until resized. This is an upstream GPUI issue. Workaround: run
  with `WAYLAND_DISPLAY= cargo run` to force the X11/XWayland backend.
