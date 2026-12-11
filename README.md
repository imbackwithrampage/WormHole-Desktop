# WormHole

A fast, native music player for YouTube Music on Windows, written in Rust, with a macOS
Music style interface. No Electron, no Chromium and no web view: egui draws the interface
and rodio plays the audio.

**Made by [imbackwithrampage](https://github.com/imbackwithrampage).**

![Listen Now](docs/mockups/home.png)

| Playlist | Now playing |
| :---: | :---: |
| ![Playlist](docs/mockups/playlist.png) | ![Up next](docs/mockups/now-playing-queue.png) |

![Full player with synced lyrics](docs/mockups/now-playing-lyrics.png)

<p align="center"><img src="docs/mockups/mini-player.png" alt="Floating mini player" width="520"></p>

## Features

- **Browse YouTube Music:** Listen Now, Browse, Radio, search, artists, albums and playlists,
  with or without signing in.
- **Your library:** likes, playlists, history and downloads once you sign in.
- **Full player:** large artwork, synced lyrics with romanization and translation, and an
  up next queue with crossfade.
- **Floating mini player:** a small window with its own search, albums and playlists, that
  you can move and resize smoothly.
- **Sound:** equalizer, volume levelling, sleep timer and a choice of output device,
  including AirPlay speakers.
- **Your own music:** Navidrome or Subsonic, WebDAV, SMB shares and local folders.
- **Extras:** listen together rooms, listening stats, Spotify playlist transfer, Last.fm and
  ListenBrainz scrobbling, SponsorBlock for music videos, and song recognition
  (experimental).
- **Look:** macOS Music style with liquid glass, light and dark, themes and 20 languages.

## Memory and CPU, compared with the website

WormHole is one native process with no browser engine inside. Here it is next to
music.youtube.com in Microsoft Edge, measured on the same PC with the same song.

| | WormHole 0.1.0 | YouTube Music in Edge |
| --- | ---: | ---: |
| **Memory in use, playing** | **89 MB** | 386 MB |
| **Memory reserved, playing** | **145 MB** | 635 MB |
| CPU, playing | 5.0% of one core | 6.8% of one core |
| Memory in use, open and not playing | 16 MB | 301 MB |
| Memory reserved, open and not playing | 139 MB | 580 MB |
| CPU, open and not playing | 3.9% of one core | 6.6% of one core |
| Processes | 1 | 10 to 11 |

In this test WormHole reserved about a quarter of the memory the website did. The CPU
difference is small.

**How it was measured** (December 2026)

- PC: Ryzen 7 4800H, 16 GB RAM, GeForce GTX 1650 Ti, Windows 11. Edge 158.
- Edge had a new, empty profile with one tab and no extensions. Both were signed out, muted,
  in a 1440 x 900 window kept on top.
- The song was *Amazing Grace* by Judy Collins (audio only, no video, no advert during the
  sample).
- After 45 seconds to settle, the figures are averages over 60 seconds, added up over all of
  each app's processes.
- **Memory in use** is the private working set, the figure Task Manager shows. **Memory
  reserved** is private bytes (committed memory).
- WormHole hands unused memory back to Windows from time to time, so its "in use" figure moves
  a lot (22 to 97 MB while playing, 8 to 26 MB when not). The reserved figure is the steadier
  comparison.
- Graphics card memory is not counted.

This is one run on one PC, so expect different numbers on yours.

## Installation

**Requirements:** Windows 10 or 11, 64-bit. No administrator rights and no other runtime
are needed.

1. Open [Releases](https://github.com/imbackwithrampage/WormHole-Desktop/releases) and download
   `WormHole-Setup-0.1.0.exe`.
2. Run it. The installer is not code signed, so Windows SmartScreen may warn you. Choose
   **More info**, then **Run anyway**.
3. In the installer window, tick **Add a desktop shortcut** if you want one, then choose
   **Install**.
4. Open WormHole from the Start menu. Sign in from the sidebar if you want your library; the
   sign-in happens in your own browser.

WormHole is installed for your user only, in `%LOCALAPPDATA%\Programs\WormHole`.

**Silent install**

```powershell
.\WormHole-Setup-0.1.0.exe /VERYSILENT
```

**Updating:** quit WormHole and run the newer installer over the old copy. Your settings,
downloads and sign-in are kept. WormHole does not update itself.

## Uninstallation

**From Windows settings**

1. Quit WormHole (including from the system tray).
2. Open **Settings > Apps > Installed apps**.
3. Find **WormHole**, choose **...**, then **Uninstall**.

**From a terminal**

```powershell
& "$env:LOCALAPPDATA\Programs\WormHole\wormhole.exe" --uninstall
```

Add `--silent` to uninstall without a window.

Uninstalling removes the app, its shortcuts and its Installed apps entry. Your settings,
downloads and sign-in stay on your PC.

**Removing everything else**

1. Sign out in WormHole before uninstalling, or remove the entries named `wormhole` in
   **Control Panel > Credential Manager > Windows Credentials**.
2. Delete the data folder. This also deletes downloaded songs and cannot be undone.

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\wormhole"
```

## Changelog

See [CHANGELOG.md](CHANGELOG.md). Latest, in 0.1.0:

- Smooth moving and resizing for the mini player.
- Lyrics stay put while the window is resized.
- Windows' own zoom animation for maximize and restore.
- Much lower CPU use during playback.

## Music add-ons

In **Settings > Playback > Add-ons**, choose **Add by URL**, paste an add-on's root URL or
its `manifest.json` address, then **Test** and **Save**. WormHole supports HTTP add-ons with a
searchable catalog and direct audio files. WormHole ships no add-ons and no sources; add only
services whose music you have the right to use.

## Build from source (Windows)

Needs Rust (MSVC toolchain), the Visual Studio C++ build tools and Inno Setup 6.

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

The installer is written to `dist\`. For a quick local build use
`cargo build --profile quick`.

The platform code for macOS and Linux is kept, but WormHole has only been built and tested on
Windows.

## Credits

- **WormHole** by [imbackwithrampage](https://github.com/imbackwithrampage).
- Fonts and icons keep their own licences, listed in `assets/fonts`.

## Licence and notices

Free software under the GNU General Public License v3.0; see [LICENSE](LICENSE). What the app
talks to is listed in [PRIVACY.md](PRIVACY.md).

WormHole is not affiliated with Google, YouTube or Apple. Album artwork in the screenshots
belongs to its owners.
