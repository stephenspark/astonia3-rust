//! Server security limits, free-slot CN allocation, and per-IP / per-session rate limiters.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Maximum concurrent client TCP sessions (matches `PLAYER_CN_BASE..COMP_CN_BASE`).
pub const MAX_TOTAL_CONNECTIONS: usize = 100;
/// Maximum unauthenticated / handshaking connections allowed simultaneously.
pub const MAX_PREAUTH_CONNECTIONS: usize = 32;
/// Maximum simultaneous connections allowed from a single client IP.
pub const MAX_CONNS_PER_IP: usize = 8;
/// Maximum time a connection may remain unauthenticated before being disconnected.
pub const PREAUTH_TIMEOUT: Duration = Duration::from_secs(15);
/// Maximum buffered plaintext bytes per session before disconnecting.
pub const MAX_CLIENT_INBUF: usize = 16 * 1024;
/// Maximum client protocol commands processed per session per server tick.
pub const MAX_CMDS_PER_TICK: usize = 16;

/// Maximum unread mail messages permitted in a single player's inbox.
pub const MAX_MAIL_INBOX: usize = 50;
/// Maximum character length for a single mail body.
pub const MAX_MAIL_BODY_LEN: usize = 240;

/// Per-IP sliding-window limits.
pub const ACCT_WRITE_LIMIT: usize = 10;
pub const ACCT_WRITE_WINDOW: Duration = Duration::from_secs(3600);
pub const AUTH_FAIL_LIMIT: usize = 20;
pub const AUTH_FAIL_WINDOW: Duration = Duration::from_secs(60);

/// Per-session write cooldowns.
pub const MAIL_SEND_COOLDOWN: Duration = Duration::from_secs(5);
pub const CLAN_CREATE_COOLDOWN: Duration = Duration::from_secs(60);

/// Allocate the lowest unused entity CN in `[base, end)`, preventing wraparound collisions.
pub fn allocate_free_cn(in_use: &[u16], base: u16, end: u16) -> Option<u16> {
    (base..end).find(|cand| !in_use.contains(cand))
}

/// Sliding-window per-IP rate limiter for account creation, deletion, and failed logins.
#[derive(Default)]
pub struct IpRateLimiter {
    events: HashMap<IpAddr, VecDeque<Instant>>,
    max_events: usize,
    window: Duration,
}

impl IpRateLimiter {
    pub fn new(max_events: usize, window: Duration) -> Self {
        Self { events: HashMap::new(), max_events, window }
    }

    /// Returns `true` if `ip` is within the rate limit and records an event at `now`.
    pub fn check_and_record(&mut self, ip: IpAddr, now: Instant) -> bool {
        let q = self.events.entry(ip).or_default();
        while let Some(&ts) = q.front() {
            if now.saturating_duration_since(ts) >= self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= self.max_events {
            return false;
        }
        q.push_back(now);
        // Periodically prune stale IP entries so map memory stays bounded.
        if self.events.len() > 1024 {
            let window = self.window;
            self.events.retain(|_, v| {
                v.back().map(|&last| now.saturating_duration_since(last) < window).unwrap_or(false)
            });
        }
        true
    }

    /// Returns `true` if `ip` is currently rate-limited without recording a new event.
    pub fn is_limited(&mut self, ip: IpAddr, now: Instant) -> bool {
        let Some(q) = self.events.get_mut(&ip) else {
            return false;
        };
        while let Some(&ts) = q.front() {
            if now.saturating_duration_since(ts) >= self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        q.len() >= self.max_events
    }
}

/// Server-wide persistent cooldown tracker keyed by account/character ID so disconnecting
/// and reconnecting cannot bypass mail or clan creation rate limits.
#[derive(Default)]
pub struct CooldownTable {
    last_used: HashMap<i64, Instant>,
}

impl CooldownTable {
    pub fn is_on_cooldown(&self, key: i64, window: Duration, now: Instant) -> bool {
        self.last_used.get(&key).is_some_and(|&last| now.saturating_duration_since(last) < window)
    }

    pub fn record(&mut self, key: i64, window: Duration, now: Instant) {
        self.last_used.insert(key, now);
        if self.last_used.len() > 2048 {
            self.last_used.retain(|_, &mut last| now.saturating_duration_since(last) < window);
        }
    }
}

static MAIL_COOLDOWNS: OnceLock<Mutex<CooldownTable>> = OnceLock::new();
static CLAN_CREATE_COOLDOWNS: OnceLock<Mutex<CooldownTable>> = OnceLock::new();

#[inline]
fn cooldown_key(account_id: i64, char_id: i64) -> i64 {
    if account_id > 0 { account_id } else { char_id }
}

/// Returns `true` if this account/character is currently within `MAIL_SEND_COOLDOWN`.
pub fn is_mail_on_cooldown(account_id: i64, char_id: i64) -> bool {
    let tbl = MAIL_COOLDOWNS.get_or_init(|| Mutex::new(CooldownTable::default()));
    let guard = tbl.lock().unwrap_or_else(|e| e.into_inner());
    guard.is_on_cooldown(cooldown_key(account_id, char_id), MAIL_SEND_COOLDOWN, Instant::now())
}

/// Record a successful mail send for this account/character across reconnects.
pub fn record_mail_sent(account_id: i64, char_id: i64) {
    let tbl = MAIL_COOLDOWNS.get_or_init(|| Mutex::new(CooldownTable::default()));
    let mut guard = tbl.lock().unwrap_or_else(|e| e.into_inner());
    guard.record(cooldown_key(account_id, char_id), MAIL_SEND_COOLDOWN, Instant::now());
}

/// Returns `true` if this account/character is currently within `CLAN_CREATE_COOLDOWN`.
pub fn is_clan_create_on_cooldown(account_id: i64, char_id: i64) -> bool {
    let tbl = CLAN_CREATE_COOLDOWNS.get_or_init(|| Mutex::new(CooldownTable::default()));
    let guard = tbl.lock().unwrap_or_else(|e| e.into_inner());
    guard.is_on_cooldown(cooldown_key(account_id, char_id), CLAN_CREATE_COOLDOWN, Instant::now())
}

/// Record a successful clan creation for this account/character across reconnects.
pub fn record_clan_created(account_id: i64, char_id: i64) {
    let tbl = CLAN_CREATE_COOLDOWNS.get_or_init(|| Mutex::new(CooldownTable::default()));
    let mut guard = tbl.lock().unwrap_or_else(|e| e.into_inner());
    guard.record(cooldown_key(account_id, char_id), CLAN_CREATE_COOLDOWN, Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn allocate_free_cn_skips_in_use_and_returns_none_when_full() {
        let used = vec![100, 101, 103];
        assert_eq!(allocate_free_cn(&used, 100, 105), Some(102));
        let full: Vec<u16> = (100..104).collect();
        assert_eq!(allocate_free_cn(&full, 100, 104), None);
    }

    #[test]
    fn ip_rate_limiter_enforces_limit_and_recovers_after_window() {
        let mut rl = IpRateLimiter::new(2, Duration::from_secs(60));
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let t0 = Instant::now();
        assert!(rl.check_and_record(ip, t0));
        assert!(rl.check_and_record(ip, t0 + Duration::from_secs(1)));
        assert!(!rl.check_and_record(ip, t0 + Duration::from_secs(2)));
        assert!(rl.is_limited(ip, t0 + Duration::from_secs(30)));
        assert!(!rl.is_limited(ip, t0 + Duration::from_secs(61)));
        assert!(rl.check_and_record(ip, t0 + Duration::from_secs(61)));
    }

    #[test]
    fn persistent_cooldown_table_enforces_window_across_reconnects() {
        let mut tbl = CooldownTable::default();
        let t0 = Instant::now();
        let window = Duration::from_secs(60);
        assert!(!tbl.is_on_cooldown(42, window, t0));
        tbl.record(42, window, t0);
        // Immediate reconnect 2s later is still throttled.
        assert!(tbl.is_on_cooldown(42, window, t0 + Duration::from_secs(2)));
        assert!(!tbl.is_on_cooldown(99, window, t0 + Duration::from_secs(2)));
        // After full window elapses, allowed again.
        assert!(!tbl.is_on_cooldown(42, window, t0 + Duration::from_secs(61)));
    }
}
