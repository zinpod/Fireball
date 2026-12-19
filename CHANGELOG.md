# Changelog

## 0.8.4 - New F9 and F10 layout, safe start after a GPU hang

- New Fireball F9 card: a status chip (Smooth, hitches or Stutter), the frame rate in a bubble with the real rate under it, pills for frame generation ("FG 2x"), the upscaler with its mode ("DLSS Balanced") and RT, the frame-time graph in a rounded well with a dot on each hitch, GPU / CPU / 1% low, the VRAM bar, and the render size and version at the foot. The full card groups Frames, Load, Memory, Reflex Frame Warp and Pipelines under their own headings.
- New Fireball F10 layout: pill tabs down a side rail, the page title with an ember underline, and a live FPS and VRAM card at the foot of the rail.
- After the game stops on a GPU failure (device hung, reset or removed), the launcher offers **Start with safe settings**: frame generation off, Reflex Frame Warp off and the upscaler back to its default, then starts the game. Nothing changes unless you click it. Translated into all 13 languages.

## 0.8.3 - Faster core, smoother frame generation, new F9/F10

A big core update, on top of everything Fireball already has (low-end mode, pipeline preload, the 8 GB memory fixes). The launcher stays Fireball's. Keep your shader cache: the first launch prepares the changed shaders once.

- CPU: command recording and list closing on worker threads, parallel lighting and post-processing splits, fewer lock stalls in descriptor tables, faster texture and streaming paths, and Reflex pausing when the game is CPU-bound.
- Frame generation and Reflex pacing: Streamline Reflex follows NVIDIA's SDK more closely, Reflex sleeps stop when Reflex is off, and frame pacing deadlines recover after a missed wait. F10 says when the chosen frame generation cannot run.
- Memory on 8 GB cards: smaller allocations on tight budgets, faster recovery from video memory pressure, and idle sharpening textures are released.
- Fixes: dark or smeared reflections on NVIDIA, black squares in sunlight, distant streetlamp light, the draw-record pool crash, AMD RDNA 4 ray tracing hangs, and black terrain on AMD.
- New sharpening option: NVIDIA Image Scaling (NIS).
- New F9 and F10 overlays (translucent, mouse-friendly, opacity and size settings), in Fireball's colours and name. The in-game font is now Archivo.

## 0.8.2 - Fireball

- On 8 GB cards, after a graphics settings change, the old copy of the game's render memory (about 1.4 GB) no longer competes with the game for room on the card while Fireball waits to let it go: it is put last in line, so Windows moves it off the card first instead of the game's textures. This should stop the drop to about 13 fps after a settings change. The memory itself is still freed at the same moment as before.
- The report line for that memory now also names what in Fireball still holds it, so the next build can free it sooner.

## 0.8.1 - Fireball

- On some 8 GB cards, changing certain graphics settings in game (such as the upscaler mode or Mirror quality) can leave the old copy of the game's render memory on the card, so video memory nearly doubles and the frame rate drops until the game is restarted. This build adds a line to the report that names what still holds the old memory, so the next build (0.8.2) can unload it. Nothing else changes.

## 0.8.0 - Fireball

- Fireball now has its own version numbers, starting at 0.8.0. Each new build counts up.
- The launcher tells you when a new build is out, test builds included, and installs it in one click.
- Low-end mode (Settings → Display) for cards without RTX: Auto, On or Off.
- New in-game look: F10 and F9 are rounded cards in the launcher's font, with page tabs, badges, a frame graph and a VRAM bar.
- Shader preparation now also builds 2,320 pipelines testers saw the game draw, so first visits stutter less.
- Discord support link in the launcher.
- Fixed a crash some 6–8 GB cards hit when the game stalls.

## 0.7.7 - Fireball test build 1

First Fireball test build.

- New name, logo and app icon. The launcher window, desktop shortcuts, installer, Start Menu entry and uninstall entry say Fireball.
- Fireball keeps its own launcher settings (`%APPDATA%\io.github.zinpod.fireball`), installs to `%LOCALAPPDATA%\Fireball` and uses its own shortcuts, so it does not touch another launcher's settings or shortcuts.
- Updates and older versions come only from https://github.com/zinpod/Fireball/releases.
- Bug reports open an issue on the Fireball repository.
- Settings has a License row that opens the license and notices.

Origin, license and notices: see LICENSE-NOTICES.md.
