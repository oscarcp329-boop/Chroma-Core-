//! Automatic profile activation (Profile Scheduler + Game Sync plugins).
//!
//! Rules are edge-triggered: a profile is activated when its condition
//! *becomes* true, so a manual choice by the user is never overridden
//! every tick. When a game exits, the profile active before it is restored.

use chrono::{Datelike, Local, NaiveTime};

use crate::profiles::{Profile, ScheduleRule};

pub fn schedule_active(r: &ScheduleRule, now: chrono::DateTime<Local>) -> bool {
    let day = now.weekday().num_days_from_monday() as u8;
    if !r.days.is_empty() && !r.days.contains(&day) {
        return false;
    }
    let (Ok(s), Ok(e)) = (NaiveTime::parse_from_str(&r.start, "%H:%M"), NaiveTime::parse_from_str(&r.end, "%H:%M")) else {
        return false;
    };
    let t = now.time();
    if s <= e { t >= s && t < e } else { t >= s || t < e } // overnight ranges
}

#[derive(Debug, Default)]
pub struct AutoSwitcher {
    prev_schedule: Option<String>,
    prev_game: Option<String>,
    /// Profile active before a game profile took over.
    pub before_game: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Activate(String),
    Nothing,
}

impl AutoSwitcher {
    /// `running` = lowercase executable names currently running.
    pub fn tick(
        &mut self,
        profiles: &[Profile],
        running: &std::collections::HashSet<String>,
        now: chrono::DateTime<Local>,
        current: Option<&str>,
        game_sync: bool,
        scheduler: bool,
    ) -> Decision {
        // Game Sync has priority over schedules.
        let game = if game_sync {
            profiles
                .iter()
                .find(|p| p.auto.processes.iter().any(|e| running.contains(&e.to_ascii_lowercase())))
                .map(|p| p.id.clone())
        } else {
            None
        };
        if game != self.prev_game {
            let was = self.prev_game.take();
            self.prev_game = game.clone();
            match game {
                Some(id) => {
                    if was.is_none() {
                        self.before_game = current.map(str::to_string);
                    }
                    return Decision::Activate(id);
                }
                None => {
                    if let Some(prev) = self.before_game.take() {
                        return Decision::Activate(prev);
                    }
                }
            }
        }
        if self.prev_game.is_some() {
            return Decision::Nothing;
        }
        let sched = if scheduler {
            profiles.iter().find(|p| p.auto.schedules.iter().any(|r| schedule_active(r, now))).map(|p| p.id.clone())
        } else {
            None
        };
        if sched != self.prev_schedule {
            self.prev_schedule = sched.clone();
            if let Some(id) = sched {
                return Decision::Activate(id);
            }
        }
        Decision::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{builtin_profiles, AutoActivation};
    use chrono::TimeZone;

    #[test]
    fn overnight_schedule() {
        let r = ScheduleRule { days: vec![], start: "22:00".into(), end: "07:00".into() };
        let at = |h| Local.with_ymd_and_hms(2026, 1, 5, h, 0, 0).unwrap();
        assert!(schedule_active(&r, at(23)));
        assert!(schedule_active(&r, at(3)));
        assert!(!schedule_active(&r, at(12)));
    }

    #[test]
    fn game_sync_activates_and_restores() {
        let mut ps = builtin_profiles();
        ps[0].auto = AutoActivation { processes: vec!["Game.exe".into()], ..Default::default() };
        let gaming = ps[0].id.clone();
        let mut sw = AutoSwitcher::default();
        let now = Local::now();
        let mut running = std::collections::HashSet::new();
        assert_eq!(sw.tick(&ps, &running, now, Some("builtin-minimal"), true, true), Decision::Nothing);
        running.insert("game.exe".to_string());
        assert_eq!(sw.tick(&ps, &running, now, Some("builtin-minimal"), true, true), Decision::Activate(gaming.clone()));
        assert_eq!(sw.tick(&ps, &running, now, Some(&gaming), true, true), Decision::Nothing);
        running.clear();
        assert_eq!(sw.tick(&ps, &running, now, Some(&gaming), true, true), Decision::Activate("builtin-minimal".into()));
    }
}
