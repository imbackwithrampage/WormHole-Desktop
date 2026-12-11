# WormHole: macOS Music layout spec

What is known about Apple's Music app on the Mac, where it comes from, and what WormHole
does with it. "Stated" means a source says it in words. "Approximated" means I have no
source that gives the number and picked a value; those are marked and can be corrected
from screenshots.

## Sources read

Apple Music User Guide for Mac (support.apple.com/guide/music):
- Customize the Music window: `/mus0cec331d6/mac`
- Use Music MiniPlayer: `/mus71d7dcfce/mac`
- Queue your songs: `/musb1e6d1c76/mac`
- View and enter lyrics: `/musf438ffc97/mac`
- Stream recommended songs: `/musa79bdeff/mac`
- Keyboard shortcuts: `/mus1019/mac`
- Transitions (AutoMix, Crossfade): `/muse5e9ec085/mac`

Apple Human Interface Guidelines (developer.apple.com/design/human-interface-guidelines):
sidebars, toolbars, menus, materials, typography, layout, color, sliders, playing-audio.

WWDC25 sessions 219 (Meet Liquid Glass) and 356 (Get to know the new design system).

Reviews: MacStories, "macOS 26 Tahoe: the MacStories Review", page 2; MacRumors, "macOS
Tahoe Review" (comments only for Music).

Not obtained: any macOS Music screenshot (the tools read text, not images), the Liquid
Glass HIG page (404), any Apple page with pixel sizes for Music.

## What the sources state

Window and sidebar
- A sidebar on the left holds Listen Now, Browse, Radio, Made For You and a Library group.
  (Apple guide, Stream recommended songs.)
- Library items: Recently Added, Artists, Albums, Songs. Pointing at "Library" in the
  sidebar shows an Edit button; the listener ticks what shows and drags items to reorder,
  then taps Done. (Customize the Music window.)
- Sidebar rows scale with the system's small / medium / large sidebar size. No more than
  two levels of hierarchy; groups fold with disclosure controls. Icons use the accent
  colour. A sidebar can be hidden from the View menu and may hide itself when the window
  narrows. (HIG: sidebars.)
- In macOS 26 sidebars float as a Liquid Glass layer and content can run under them (HIG,
  sidebars; the macOS 27 page speaks of "edge-to-edge sidebars"). MacRumors comments call
  Tahoe sidebars "a floating slab of Liquid Glass" (opinion).

Playback controls (Tahoe)
- "The playback controls have been moved to the bottom and placed in a pill-shaped
  rectangle that is much more transparent than the Finder and Safari toolbars"
  (MacStories). Clicking the album artwork on the bar opens the MiniPlayer (Apple guide).

Panels
- Playing Next (Up Next) is a panel at the right. At its top: a Clear link, an AutoPlay
  button that is red when on, and an AutoMix / Crossfade button in the top-right corner.
  History is above it, reached by scrolling up. Songs drag to reorder, Delete removes,
  double-click plays. The queue is saved on quit. (Queue your songs.)
- Lyrics: a Lyrics button opens lyrics beside the player, in time with the music; the Full
  Screen Player shows lyrics on the right. (View and enter lyrics.)
- Song transitions: Settings > Playback > Song Transitions: AutoMix or Crossfade, with a
  Seconds slider for Crossfade. (Transitions.)

MiniPlayer
- Album artwork with controls that appear when the pointer is over it; window buttons
  top left (green = Full Screen Player); below the artwork a seek slider; buttons for
  volume, Lyrics and Playing Next (bottom right); More > Hide Artwork gives a controls-only
  strip. (MiniPlayer page.)

Shortcuts (Apple guide)
- Space play/pause; Return play from start; Left/Right arrows previous/next; Option-Command
  arrows seek; Command-Up/Down volume; Option-Command-U Up Next; Shift-Command-F Full
  Screen Player; Option/Shift-Command-M MiniPlayer; Command-L show current song; Command-F
  search; Command-N new playlist; Command-Comma settings.

Type, colour, shape (HIG; some from a summarised extract, to be checked live)
- macOS body text 13 pt, minimum 10 pt; Large Title 26, Title 1 22, Title 2 17, Title 3 15,
  Headline 13 bold, Callout 12, Subheadline 11, Footnote/Caption 10. Prefer Regular,
  Medium, Semibold, Bold.
- Accent colour drives sidebar icons. System red (dark) #FF4245; pink #FF375F.
- Shapes: capsules use half the height as radius; concentric shapes use parent radius
  minus padding; Mini/Small/Medium controls keep rounded rectangles, Large controls are
  capsules (WWDC25 356).
- Menus: icons all or none in a group; checkmark for the active item; one level of
  submenu; verbs in title case (HIG: menus).
- Materials: regular glass for text-heavy surfaces (sidebars, popovers); clear glass only
  over media; no glass on glass (WWDC25 219, HIG: materials).
- Sliders: narrow lozenge thumb; filled track up to the thumb (HIG: sliders).

## What WormHole does (decisions)

Stated by sources, built as stated:
1. Sidebar on the left: Listen Now, Browse, then Library (Recently Added, Artists, Albums,
   plus Downloaded and History) and Playlists. "Edit" appears when the pointer is over the
   Library heading; ticks and drag handles; Done.
2. Playback bar at the bottom as a floating pill; clicking its artwork opens the player.
3. Playing Next panel at the right with Clear, AutoPlay (accent when on) and the song
   transition button (Crossfade / AutoMix), History above.
4. Lyrics beside the player; Full Screen Player with lyrics at the right.
5. MiniPlayer as described; the shortcuts above.
6. Windows caption buttons, WormHole's name, real YouTube Music content, no Apple marks.

Approximated (no source gives the number):
- Sidebar width 240 px, row height 36, corner radius 10, floating inset 8.
- Bar height 60, radius 30 (capsule), width up to 1200.
- Page title 34 bold; shelf title 20 bold; row text 13.5.
- Glass blur and tint strengths, hover and selected fills, animation timings (150 to 350 ms
  with a spring-style ease).
- Radio is left out: WormHole has no radio service, and nothing is shown that does nothing.

Not verifiable here: how Apple draws the bar's inner layout (which controls sit left,
centre and right) in Tahoe, the sidebar's exact look in Music, the Full Screen Player's
layout beyond "lyrics on the right". These follow macOS Music as remembered and are open to
correction by macOS screenshots.
