# Changelog

All notable changes to WormHole. The first release is 0.1.0; the entries below are the work
that went into it, newest first.

## 0.1.0 - December 2026

### 10-11 December

**Changed**
- The mini player now holds still on screen while you move or resize it; only the player
  you see changes. This removes the blinking, jumping and doubled frames.
- Maximize and restore use Windows' own zoom animation instead of a fade through black.
- The mini player behaves like a small app window: it can be minimized, and search, albums,
  artists, playlists and menus open inside it.

**Fixed**
- Lyrics no longer vanish or jump while the window is being resized.
- A muddy glow behind the cover in the black theme.
- A ghost shadow box around the mini player.

### 9 December

**Changed**
- Much lower CPU use while playing, from about 113% to 33% of one core, and from 99% to 8%
  in the full player (measured on the development PC).

**Removed**
- Discord activity.

### 8 December

**Added**
- A two-panel floating mini player and a new full player.
- Music video decoding on the graphics card.
- A choice of app icons.

**Changed**
- Settings are grouped into categories, with new icons and toolbar pills.
- Home and Library redesigned, and moving artwork behind the player.
- Liquid glass pills across the app, with hover effects and macOS style window buttons.

### 7 December

**Added**
- Liquid glass for the player bar and the mood chips, with sliders in Settings.

### 3 December

**Added**
- A Sources page for your own music: Navidrome or Subsonic, WebDAV, SMB shares and folders.

### 2 December

**Added**
- Radio and Stats pages.
- An equalizer in the quality popup.
- A graphics card choice.
- Lossless FLAC and WAV through add-ons.

**Changed**
- One macOS Music style look, with an optional docked sidebar layout.
- A wider Settings page.
- Memory is handed back to Windows while WormHole is idle.

### 1 December

**Added**
- First WormHole build, a modified version of
  [ytm-rs](https://github.com/grapedjuice/ytm-rs) 0.4.0 by grapedjuice and contributors,
  with its own name, icon, welcome screen and installer.
