//! "Best part": where a song's chorus first comes in, found from its time-synced lyrics (the
//! most repeated lyric), so one tap can jump there. Pure: it takes the lines, not the audio.
//! WormHole's own code for an idea BitChord has; it reads no network.

use crate::lyrics::{Line, Sync};

/// Nothing in a song's opening seconds counts.
const SKIP_HEAD_MS: i32 = 5_000;
/// A best part needs some song left after it.
const SKIP_TAIL_MS: i32 = 30_000;
/// Interludes and skits have no best part.
const MIN_SONG_MS: i32 = 60_000;

fn key(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The first time the chorus comes round, in ms: the earliest line of the most repeated
/// lyric, walked back over the few lines of its block that come before it. None when nothing
/// repeats, the lyrics aren't timed, or the song is too short.
pub fn chorus_ms(lines: &[Line], sync: Sync, dur_ms: i32) -> Option<i32> {
    if sync == Sync::None || (dur_ms > 0 && dur_ms < MIN_SONG_MS) {
        return None;
    }
    let timed: Vec<&Line> = {
        let mut v: Vec<&Line> = lines.iter().filter(|l| !l.instrumental && l.start >= 0 && !l.text.trim().is_empty()).collect();
        v.sort_by_key(|l| l.start);
        v
    };
    if timed.len() < 4 {
        return None;
    }
    let keys: Vec<String> = timed.iter().map(|l| key(&l.text)).collect();
    let mut counts = std::collections::HashMap::<&str, usize>::new();
    for k in keys.iter().filter(|k| k.chars().count() >= 4) {
        *counts.entry(k.as_str()).or_default() += 1;
    }
    let most = counts.values().copied().max().filter(|m| *m >= 2)?;
    let limit = if dur_ms > 0 { dur_ms - SKIP_TAIL_MS } else { i32::MAX };
    let first = (0..keys.len()).find(|&i| counts.get(keys[i].as_str()) == Some(&most) && timed[i].start >= SKIP_HEAD_MS && timed[i].start <= limit)?;
    // Lines that repeat about as often are the same block: a chorus is heard from its first line.
    let mut start = first;
    while start > 0 {
        let count = counts.get(keys[start - 1].as_str()).copied().unwrap_or(0);
        if count < 2 || count + 1 < most || timed[start - 1].start < SKIP_HEAD_MS || first - start >= 4 {
            break;
        }
        start -= 1;
    }
    // A moment before the first word, so it doesn't open mid-breath.
    Some((timed[start].start - 250).max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: i32, text: &str) -> Line {
        Line { start, dur: 3000, text: text.into(), ..Default::default() }
    }

    #[test]
    fn the_first_round_of_the_most_repeated_lines_is_the_best_part() {
        let lines = vec![
            line(8_000, "Walking down the empty street"),
            line(12_000, "Nobody there to meet"),
            line(30_000, "Oh we are the champions tonight"),
            line(34_000, "Shining like the stars so bright"),
            line(50_000, "Second verse is something new"),
            line(54_000, "Different words for me and you"),
            line(70_000, "Oh we are the champions tonight"),
            line(74_000, "Shining like the stars so bright"),
        ];
        assert_eq!(chorus_ms(&lines, Sync::Line, 200_000), Some(29_750));
    }

    #[test]
    fn nothing_without_repeats_timing_or_length() {
        let lines: Vec<Line> = (0..6).map(|i| line(10_000 + i * 4000, &format!("different line number {i}"))).collect();
        assert_eq!(chorus_ms(&lines, Sync::Line, 200_000), None);
        let rep = vec![line(10_000, "la la la la"), line(20_000, "la la la la"), line(30_000, "x x x x x"), line(40_000, "y y y y y")];
        assert_eq!(chorus_ms(&rep, Sync::None, 200_000), None);
        assert_eq!(chorus_ms(&rep, Sync::Line, 50_000), None);
    }
}
