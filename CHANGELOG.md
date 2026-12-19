# Changelog

## 0.8.1-beta.1 - Fireball test build

- Test build for 8 GB cards. Changing some graphics settings in game (for example the upscaler mode or mirror quality) can leave the old copy of the game's render memory on the card, so video memory doubles and the frame rate drops. This build does not fix that yet: it adds one line to the report that says what still holds the old memory, so the next build can fix it.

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
