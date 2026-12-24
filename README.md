# Dream Team PC for PS5

> [!WARNING]
> **NEVER run random, untrusted PowerShell scripts from strangers.** Not from issues, comments, Discord or videos.
> A command like `iex (irm ...)` downloads and runs a program from someone else's site, and can take over your PC.
> This project never asks you to paste one: the only PowerShell it uses is in its own files and releases.
> If a comment tells you to run one, don't, and report it.

Mario & Luigi: Dream Team (3DS) on a jailbroken PS5, with the
[Dream Team PC](https://github.com/meandmydawgcoco-collab/dream-team-pc) features: the smart
layout (the screens follow the game, giant battles shown as one wide picture), the controller menu
(cheats, display settings, test spots, save states) and the DualSense's own features. It runs on
[Zakuro](https://github.com/fearkov/zakuro) (the PS5 core is a patch to Zakuro 0.2.33) and draws
with [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (Mesa RADV).

## Bring your own game

**No game files are in this repository or its releases, and none ever will be.**
You need your own decrypted dump of the European 3DS game (title `00040000000D9000`) and, for the
cheats and test spots, its 1.1 update (`0004000E000D9000`).

The PS5 app that runs fast has the game's own code built into it, made from your dump on your PC.
That app is yours alone: never share your `eboot.bin`. So this release is the source and the
scripts to build it, not a ready-made app.

## Status

Tested on one PS5 (jailbroken, homebrew installed to `/data/homebrew/PPSA93170`):

- The game runs with its recompiled code built in (169,793 functions), the 1.1 update, the texture
  pack and the smart layout.
- **21 places played on the PS5 (v0.1.0):** all five giant battles (Torkscrew, Earthwake, the beach,
  Zeekeeper and the final one), eight real-world areas and eight Dream World areas, each reached
  with the controller menu's test spots. No crash or error in any of them, and each matched the
  PC version.
- **Up to true 4K** (Resolution 9x in the menu): about 58 to 60 frames a second at all 21 of those places, with a
  short hitch when a new area loads. 5x (1200p) is the default.
- DualSense controls, rumble and the light bar (Luigi's green on the field, red in battles, purple
  in giant battles).

Not yet done:

- Loading the game's code from a separate file (`00040000000D9000.ps5.so`) instead of building it
  into the app. Until that works, you must build the app yourself.

Test builds (built with `ZAKURO_TEST_AUTOPLAY=1`, never for playing) can playtest a PS5 over the
network without Remote Play, from a folder called `test-data` in `zakuro-data` (their own saves,
never the player's): a file called `shots` saves both screens as pictures every 5 seconds, `press`
takes button presses, and `tour` visits every test spot in turn. A normal build ignores all of them.

## Controls

| PS5 | 3DS | In the game |
| --- | --- | --- |
| Circle | A | Mario's action, talk, confirm (Cross and Circle can be swapped in the settings) |
| Cross | B | Luigi's action, back |
| Triangle | X | |
| Square | Y | |
| Options | START | Menu |
| L1 / R1 | L / R | |
| Left stick | Circle Pad | Walk |
| Touchpad | Touch screen | Touch the bottom screen |
| Touchpad click | | The controller menu (cheats, display, test spots, save states, the app's settings) |
| Right stick click | | Both screens side by side, and back |
| Options + Touchpad click | | Quit to the PS5 home screen |

## Building the app

You need a Windows PC with WSL (Ubuntu), about 30 GB free and a couple of hours the first time.

1. **Tools on Windows**: Rust (`rustup target add x86_64-unknown-freebsd`, `rustup component add rust-src`),
   Visual Studio 2022 Build Tools with its clang (or the LLVM release from llvm.org), Git for Windows, and the
   [ps5-payload-sdk](https://github.com/ps5-payload-dev/sdk) v0.50 unpacked in `sdk-bin/`.
2. **Zakuro with the PS5 changes**: get Zakuro's source at version 0.2.33 (https://github.com/fearkov/zakuro)
   into `zakuro-dt/`, then `git apply zakuro-patch/dream-team-ps5.patch` inside it.
3. **The PS5 core**: in Git Bash, `bash ps5/build-core.sh zakuro-dt target-dt-std`.
4. **WSL, once**: `sudo bash ps5/wsl/01-packages.sh`, then `bash ps5/wsl/02-build.sh`
   (fetches and builds PS5_Vulkan's RADV).
5. **Your game's code**: build the patched Zakuro for Windows (`cargo build --release -p zakuro` in
   `zakuro-dt/`) and run `zakuro.exe --port-code "<your game>.cia" "<its 1.1 update>.cia" ps5/out/game-code-dt`
   (`-` instead of the update if you have none). It takes a few seconds and writes the game's code as C.
   Then in WSL `bash ps5/wsl/04-game-code.sh dt` (about 520 MB of C: on a PC with 16 GB, `JOBS=8` in
   front of it keeps the memory in check).
6. **The app**: in WSL `bash ps5/wsl/03-link.sh dt`. It makes `ps5/out/app-PPSA93170/`
   (`eboot.bin`, `sce_sys`, `sce_module`).
7. **On the PS5**: copy that folder to `/data/homebrew/PPSA93170/`, put your game there as
   `game.cia` (or `.3ds`) and the update as `update.cia`, and register the app with your homebrew loader.

Saves, settings and logs are kept in `/data/homebrew/PPSA93170/`.

## RecompStore

`ps5/package/dream-team/recompstore-entry.json` is the catalog entry. Its title ID `PPSA93170` was
checked as free in RecompStore's catalog. Because the fast app holds your game's code, the store
can't hand out a ready-made one, so it isn't listed there yet. It will be once the separate
game-code file loads on the console.

## Licenses

- This repository's own files: MIT (`LICENSE`).
- Zakuro: MIT (`zakuro-patch/LICENSE-zakuro.txt`).
- PS5_Vulkan, its Mesa fork and payload SDK fork are fetched by `02-build.sh` under their own licenses
  (GPL-3.0-or-later / MIT). None of their files are in this repository. An app you build links
  PS5_Vulkan's RADV (GPL-3.0-or-later): if you ever share a built app, offer its source under GPL-3.
  But never share an app with your game's code in it.

Mario & Luigi is Nintendo's. This project is not made or endorsed by Nintendo.

## Request a feature

Is there something you'd like to see? [Open an issue](https://github.com/meandmydawgcoco-collab/dream-team-ps5/issues/new)
and describe it. Feature requests are shared across all of these game ports, and we'll try to add them to
every game, not just this one.
