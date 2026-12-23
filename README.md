# Grue

A personal, macOS-only fork of [Zed](https://github.com/zed-industries/zed) restyled to look and move like an Apple app. It installs beside stock Zed with its own name, icon, bundle id and data folders, and keeps everything Zed does: language servers, git, debugger, vim mode, agents, extensions, splits and remote projects.

![Grue](./assets/readme/grue.png)

The name comes from the monster in Zork: "It is pitch black. You are likely to be eaten by a grue."

### What's different

- **Cards on glass.** Editor and terminal are rounded cards on one sheet of frosted glass. Space separates surfaces, not divider lines. No title bar: tabs share the top row with the traffic lights as one pill-shaped segmented control.
- **Themes.** Ten calm built-in themes (Dark, Light, Ember, Tide, Dusk, Midnight, Cobalt, Glacier, Steel, Sky), Midnight by default, plus Blue Hour, which shifts through the blues with the time of day. Fourteen more have a drawn scene behind the cards instead of a plain glow: Moonlight, Surf, Bonfire, Sunset, Blueprint, Iceberg, Foundry, Clouds, Lantern (something is watching), Phosphor, Arcade, Bleen, Bubblegum and Matcha. Most share softened Monokai Vibrant code colours. Go highlighting is extended for parameters and the object before a dot.
- **Motion.** The current-line highlight, cursor, tabs and panels glide on interruptible springs. The terminal edge follows the pointer and a quick flick down closes it. Respects macOS Reduce motion and Reduce transparency.
- **Focus mode.** `cmd-shift-.` dims everything except the function the cursor is in.
- **Terminal command cards.** In zsh, each command and its output gets a card with a Done, Failed or Running chip and its duration. No `~/.zshrc` changes. A failed Go test marks the failing lines in the editor with the message beside them.
- **Quiet editor.** Line numbers show only near the cursor, or all of them while the pointer is over the editor. Text fades out at the card's edges.
- **Stays out of Zed's way.** On first run it copies your Zed settings, keymap and extensions once, and never writes to stock Zed's data. Auto-update and telemetry are off.

![Lantern, Arcade, Blueprint and Matcha themes](./assets/readme/grue-themes.png)

### Install

Needs Rust, Xcode and `cmake` (`brew install cmake`). Quit Grue first, then:

```sh
script/install-grue
```

It builds a release, signs it ad hoc for this Mac and installs `/Applications/Grue.app`. A build takes about 15 minutes.

### Staying current with Zed

The fork tracks Zed's stable release branches (currently `v1.34.x`) and merges them, never rebases. New code lives in new files and the `grue` crate, and edits to Zed's own files are kept small so merges stay easy. Windows and Linux code is left as upstream wrote it.

### Licensing

Grue is a modified version of Zed by Zed Industries, Inc., changed since December 2026. It is not affiliated with or endorsed by Zed Industries. Like Zed, its source code is licensed primarily under GPL-3.0-or-later, with Apache-2.0 components where marked. See [`LICENSE-GPL`](./LICENSE-GPL) and [`LICENSE-APACHE`](./LICENSE-APACHE).
