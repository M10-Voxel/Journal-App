//! When the automatic sync runs, as the app's `src/sync/driveSchedule.ts`: a sync with nothing new costs no request
//! (local data unchanged) or one (the cloud file's version); saving starts one only after a quiet moment and never more
//! often than every half minute; failures wait longer each time.
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// When this device syncs by itself (J-TerminaL's own setting, as the app keeps its own on its device):
/// `save` after changes are saved (and a look at the cloud every few minutes), `interval` every few minutes, `close`
/// when the window is hidden and when J-TerminaL ends, `quit` only when J-TerminaL ends, `manual` never.
/// Every automatic choice also syncs once at the start, so this device begins with the others' changes.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Moment { Save, Interval, Close, Quit, #[default] Manual }

pub const MOMENTS: [Moment; 5] = [Moment::Save, Moment::Interval, Moment::Close, Moment::Quit, Moment::Manual];
/// The interval's bounds: at least two minutes (Drive's limits, and a sync is not free), at most a day.
pub const MIN_MINUTES: u32 = 2;
pub const MAX_MINUTES: u32 = 1440;
pub const DEFAULT_MINUTES: u32 = 15;

impl Moment {
    pub fn automatic(self) -> bool { self != Moment::Manual }
    pub fn index(self) -> usize { MOMENTS.iter().position(|m| *m == self).unwrap_or(4) }
}

/// After a save: wait for this quiet time, but never longer than `SAVE_MAX_WAIT` after the first unsynced change.
pub const SAVE_QUIET: Duration = Duration::from_secs(20);
pub const SAVE_MAX_WAIT: Duration = Duration::from_secs(120);
/// Never two automatic syncs closer than this.
pub const MIN_GAP: Duration = Duration::from_secs(30);
/// With `save`, the others' changes are looked for this often (one request when nothing changed).
pub const REMOTE_POLL: Duration = Duration::from_secs(5 * 60);
/// The first sync after the start (the app waits as long).
pub const START_DELAY: Duration = Duration::from_secs(4);
/// A busy state (a save in progress, local data changed during the sync) retries this soon, without counting.
pub const BUSY_RETRY: Duration = Duration::from_secs(15);
/// How long ending waits for its sync.
pub const END_LIMIT: Duration = Duration::from_secs(20);

/// After `failures` failed syncs in a row: one minute, doubling up to an hour; Google's request limit waits at least
/// five minutes.
pub fn retry_delay(failures: u32, rate_limited: bool) -> Duration {
    let minutes = 2u64.saturating_pow(failures.saturating_sub(1)).min(60);
    let delay = Duration::from_secs(minutes * 60);
    if rate_limited { delay.max(Duration::from_secs(5 * 60)) } else { delay }
}

pub fn is_rate_limit(message: &str) -> bool {
    let lower = message.to_lowercase();
    ["http 429", "anfragelimit", "ratelimit", "rate_limit"].iter().any(|word| lower.contains(word))
}

pub fn is_busy(message: &str) -> bool {
    let lower = message.to_lowercase();
    is_cloud_race(message) || ["arbeitet bereits", "während der synchronisierung geändert", "lokale änderungen konnten nicht gespeichert"].iter().any(|word| lower.contains(word))
}

/// The cloud file got a new version between reading and writing it: another program synced at the same moment. With the
/// app open on the same journal that is common – it syncs J-TerminaL's changes too, about as soon. Not a failure: a new
/// exchange reads the newer version (which usually holds the same change already) and goes through.
pub fn is_cloud_race(message: &str) -> bool { message.to_lowercase().contains("cloud-stand hat sich") }

/// How often one sync starts over after such a race, and how long it waits first (the other program's sync to end).
pub const RACE_ATTEMPTS: u32 = 3;
pub const RACE_PAUSE: Duration = Duration::from_secs(2);

/// When a save-triggered sync runs (offsets from one clock): after the quiet time, at most `SAVE_MAX_WAIT` after the
/// first change, and not before `MIN_GAP` after the last sync.
pub fn save_due(now: Duration, first_change: Duration, last_change: Duration, last_run: Option<Duration>) -> Duration {
    let quiet = (last_change + SAVE_QUIET).min(first_change + SAVE_MAX_WAIT);
    quiet.max(last_run.map_or(Duration::ZERO, |run| run + MIN_GAP)).max(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn failures_wait_longer_up_to_an_hour() {
        assert_eq!([1, 2, 3, 7, 8, 30].map(|n| retry_delay(n, false).as_secs() / 60), [1, 2, 4, 60, 60, 60]);
        assert_eq!(retry_delay(1, true), S(300));
        assert_eq!(retry_delay(8, true), S(3600));
        assert!(is_rate_limit("Google Drive: HTTP 429 (rateLimitExceeded)."));
        assert!(is_busy("Lokale Daten wurden während der Synchronisierung geändert. Erneut versuchen."));
        assert!(!is_busy("Google Drive ist nicht erreichbar"));
        // The app wrote the cloud between J-TerminaL's reading and writing it (HTTP 412), or during the download.
        assert!(is_cloud_race("Der Cloud-Stand hat sich geändert. Bitte erneut synchronisieren.") && is_busy("Der Cloud-Stand hat sich geändert. Bitte erneut synchronisieren."));
        assert!(is_cloud_race("Der Cloud-Stand hat sich während des Downloads geändert. Bitte erneut synchronisieren."));
        assert!(!is_cloud_race("Kein Cloud-Stand vorhanden."));
    }

    #[test]
    fn saving_waits_for_quiet_but_not_forever_and_keeps_the_gap() {
        // Typed at 100 s: 20 s later.
        assert_eq!(save_due(S(100), S(100), S(100), None), S(120));
        // Still typing at 210 s after starting at 100 s: at most two minutes after the first change.
        assert_eq!(save_due(S(210), S(100), S(210), None), S(220));
        assert_eq!(save_due(S(215), S(100), S(215), None), S(220));
        // The last sync was at 115 s: not before 145 s.
        assert_eq!(save_due(S(100), S(100), S(100), Some(S(115))), S(145));
        // Already due: now.
        assert_eq!(save_due(S(500), S(100), S(100), None), S(500));
        assert!(Moment::Save.automatic() && !Moment::Manual.automatic());
        assert_eq!(Moment::default(), Moment::Manual);
    }
}
