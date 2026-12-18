<p align="center">
  <img src="assets/logo/fireball-logo-512.png" alt="Fireball logo" width="200">
</p>

<h1 align="center">Fireball</h1>

<p align="center">
  <a href="https://github.com/zinpod/Fireball/releases"><b>Download the latest build</b></a>
</p>

Fireball is a launcher and runtime for playing the Xbox Series version of the game on a Windows PC, using your own copy of the game. Fireball does not include any game files, game code, game assets or saves: you need to supply the game yourself.

> **Test builds:** Fireball is in early testing. Expect rough edges, and please report what you see (see [Reporting a problem](#reporting-a-problem)).

## Requirements

- Windows 10 or Windows 11, 64-bit
- A CPU with AVX2 (most Intel CPUs from 2013 on, AMD Ryzen and newer)
- A DirectX 12 graphics card with **8 GB or more** of video memory. NVIDIA RTX cards are recommended.
- Your own copy of the Xbox Series version of the game
- Enough free disk space for the shader cache (allow several GB)

Tested on: AMD Ryzen 5 7600X3D, NVIDIA GeForce RTX 3060 12 GB, 16 GB RAM.

## Install

1. Open the [Releases page](https://github.com/zinpod/Fireball/releases) and pick the newest build.
2. Download **one** of these:
   - `Fireball-Setup.exe` – installer (installs for your Windows user, no admin rights needed), or
   - `Fireball-win64.zip` – portable version. Extract it to a folder of its own, outside the game folder.
3. Optional but recommended: also download `SHA256SUMS.txt` and check the file in PowerShell, for example `Get-FileHash -Algorithm SHA256 .\Fireball-Setup.exe`. The result must match the line in `SHA256SUMS.txt`.
4. Start Fireball: use the **Fireball** shortcut from the installer, or run `fireball-launcher.exe` from the portable folder.
5. On first start, choose your game folder when asked, then install the recommended files on the **Runtimes** page.
6. Press **Play**. The first start prepares shaders and takes longer than later starts.

Keep `fireball-launcher.exe`, `fireball.exe` and the `shader-replace` folder together in the same folder.

If Windows says the Microsoft Edge WebView2 Runtime is missing, install the Evergreen WebView2 Runtime from Microsoft and start Fireball again.

## Known issues

- This is a test build. Crashes, missing effects and performance problems are possible.
- AMD graphics cards are not the main target and may crash during shader preparation.
- The first launch after an install or update spends extra time preparing shaders.
- The update button only offers builds published on this repository's Releases page.
- Some file names (`fireball.exe`, `fireball-launcher.exe`, `Fireball-win64.zip`) still use the old internal names. They will be renamed in a later build.

## Reporting a problem

Open an issue on the [Issues page](https://github.com/zinpod/Fireball/issues), or send the details to the person who gave you the build. Please include:

1. **What happened**, what you expected, and the steps to make it happen again.
2. **Logs:** attach `launcher.log`. The launcher's **Logs** page has an **Open Logs Folder** button, or open the folder yourself. For the installed version this folder is normally `%APPDATA%\io.github.zinpod.fireball\logs`; for a portable copy with `fireball-portable.txt` it is the `logs` folder next to `fireball-launcher.exe`.
3. **Diagnostics:** after a crash, use **Copy diagnostics** on the crash card and paste the text into your report.
4. **Screenshots or a short video** of the problem, and a screenshot of the launcher's **System** page.
5. Your **CPU, graphics card, video memory, RAM, Windows version and graphics driver version**.

Do not attach game files or saves.

## License

Fireball is licensed under GPL-3.0-or-later. See [LICENSE](LICENSE) and [LICENSE-NOTICES.md](LICENSE-NOTICES.md).

Technical details, settings and build instructions: [docs/technical-guide.md](docs/technical-guide.md).
