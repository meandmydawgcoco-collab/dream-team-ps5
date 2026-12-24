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
[Zakuro](https://github.com/fearkov/zakuro) (version 0.2.33, changed for the PS5) and draws
with [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (Mesa RADV).

## How to play

**No game files are in this repository or its releases, and none ever will be.**
You need a jailbroken PS5, a Windows PC, and your own decrypted dump of the European 3DS game (title `00040000000D9000`) and, for the cheats and test spots, its 1.1 update (`0004000E000D9000`).

1. Download **Dream-Team-PS5.zip** and **Make-PS5-game-file.zip** from the
   [latest release](https://github.com/meandmydawgcoco-collab/dream-team-ps5/releases/latest).
2. **On your PC**, unzip the second one and double-click `Make-PS5-game-file.exe`. Pick your game (and its update, if you use it). It makes
   `00040000000D9000.ps5.prx`, the game's code turned into PS5 code. It's a big game: this took 16 minutes on a 6-core laptop processor (Ryzen 5 7535HS), and older PCs take longer. It keeps the PC busy.
   The first time it downloads a C compiler (Zig, about 100 MB, from ziglang.org or its mirrors).
3. **On your PS5**, put the app's folder `PPSA93170` in `/data/homebrew/`, and copy these next to its `eboot.bin`:
   - your game, as `game.cia` (or `.3ds`)
   - the update, as `update.cia`, if you picked it in step 2
   - `00040000000D9000.ps5.prx`
4. Register the app with your homebrew loader and start it.

If a file is missing or didn't copy fully, the app says so in a PS5 notification and stops.

**Never share your `.ps5.prx`**: it's the game's own code, for your PS5 only. The app itself has no game code in it.

## Status

Tested on one PS5 (jailbroken, homebrew installed to `/data/homebrew/PPSA93170`):

- The game runs with its recompiled code (169,793 functions), the 1.1 update, the texture
  pack and the smart layout.
- **21 places played on the PS5 (v0.1.0):** all five giant battles (Torkscrew, Earthwake, the beach,
  Zeekeeper and the final one), eight real-world areas and eight Dream World areas, each reached
  with the controller menu's test spots. No crash or error in any of them, and each matched the
  PC version.
- **Up to true 4K** (Resolution 9x in the menu): about 58 to 60 frames a second at all 21 of those places, with a
  short hitch when a new area loads. 5x (1200p) is the default.
- DualSense controls, rumble and the light bar (Luigi's green on the field, red in battles, purple
  in giant battles).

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

## Building it yourself

All the source is here as normal files: `zakuro/` is Zakuro 0.2.33 with the PS5 changes, `ps5/` is the PS5 app and
`ps5/maker/` the PC tool. You need a Windows PC with WSL (Ubuntu), about 30 GB free and a couple of hours the first time.

1. **Tools on Windows**: Rust (`rustup target add x86_64-unknown-freebsd`, `rustup component add rust-src`),
   Visual Studio 2022 Build Tools with its clang (or the LLVM release from llvm.org), Git for Windows, and the
   [ps5-payload-sdk](https://github.com/ps5-payload-dev/sdk) v0.50 unpacked in `sdk-bin/`.
2. **The PS5 core**: in Git Bash, `bash ps5/build-core.sh "$PWD/zakuro" "$PWD/target-dt-std"`.
3. **WSL, once**: `sudo bash ps5/wsl/01-packages.sh`, then `bash ps5/wsl/02-build.sh`
   (fetches and builds PS5_Vulkan's RADV).
4. **The app**: in WSL `NO_GAME_CODE=1 bash ps5/wsl/03-link.sh dt`. It makes `ps5/out/app-PPSA93170/`
   (`eboot.bin`, `sce_sys`, `sce_module`).
5. **The PC tool**: in Git Bash with MinGW's gcc, `bash ps5/maker/build.sh`.

Saves, settings and logs are kept in `/data/homebrew/PPSA93170/`.

## Licenses

- **The app and the PC tool you download are GPL-3.0-or-later** (`LICENSE-GPL-3.0.txt`), because they contain parts of
  [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (commit `7f492b4c6f67a4e8c8c67a4272cfeef22abea9cc`: its RADV
  driver, its small `libc.prx` and `ps5-native-tool`). This repository, that commit and what its scripts fetch are the full source.
- This repository's own files: also MIT (`LICENSE`). Zakuro and 3dsrecomp: MIT (`zakuro/LICENSE`).
- `ps5/maker/native/`: ps5-native-tool, GPL-3.0-or-later. `ps5/maker/zlib/`: zlib's own license.

Mario & Luigi is Nintendo's. This project is not made or endorsed by Nintendo.

## Request a feature

Is there something you'd like to see? [Open an issue](https://github.com/meandmydawgcoco-collab/dream-team-ps5/issues/new)
and describe it. Feature requests are shared across all of these game ports, and we'll try to add them to
every game, not just this one.
