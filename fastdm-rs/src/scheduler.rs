use std::collections::HashSet;

use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};

pub const SCHEDULE_WAIT: &str = "Waiting for schedule";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct QueueSchedule {
    pub enabled: bool,
    pub start_minute: u16,
    pub stop_minute: Option<u16>,
    pub weekdays: [bool; 7],
}

impl Default for QueueSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            start_minute: 0,
            stop_minute: None,
            weekdays: [true; 7],
        }
    }
}

impl QueueSchedule {
    pub fn valid(&self) -> bool {
        self.weekdays.iter().any(|day| *day)
            && self.start_minute < 1440
            && self
                .stop_minute
                .is_none_or(|stop| stop < 1440 && stop != self.start_minute)
    }

    fn matches(&self, day: usize, minute: u16) -> bool {
        if !self.valid() {
            return false;
        }

        if let Some(stop) = self.stop_minute {
            if stop < self.start_minute {
                return (self.weekdays[day] && minute >= self.start_minute)
                    || (self.weekdays[(day + 6) % 7] && minute < stop);
            }
            return self.weekdays[day] && (self.start_minute..stop).contains(&minute);
        }
        self.weekdays[day] && minute >= self.start_minute
    }
}

#[derive(Default)]
pub struct QueueScheduler {
    schedule: QueueSchedule,
    drain_run: bool,
    pub open: bool,
    pub held: HashSet<String>,
}

impl QueueScheduler {
    pub fn update(&mut self, schedule: QueueSchedule, has_work: bool) {
        let now = Local::now();
        self.advance(
            schedule,
            has_work,
            now.weekday().num_days_from_monday() as usize,
            (now.hour() * 60 + now.minute()) as u16,
        );
    }

    fn advance(&mut self, schedule: QueueSchedule, has_work: bool, day: usize, minute: u16) {
        if self.schedule != schedule || !has_work {
            self.drain_run = false;
        }
        self.schedule = schedule;
        let in_window = schedule.matches(day, minute);
        if schedule.enabled && schedule.stop_minute.is_none() && in_window && has_work {
            self.drain_run = true;
        }
        self.open = !schedule.enabled || in_window || self.drain_run;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_day_and_excludes_stop_minute() {
        let schedule = QueueSchedule {
            start_minute: 8 * 60,
            stop_minute: Some(9 * 60),
            weekdays: [true, false, false, false, false, false, false],
            ..Default::default()
        };
        assert!(!schedule.matches(0, 479));
        assert!(schedule.matches(0, 480));
        assert!(schedule.matches(0, 539));
        assert!(!schedule.matches(0, 540));
        assert!(!schedule.matches(1, 480));
    }

    #[test]
    fn overnight_window_uses_the_day_it_started() {
        let schedule = QueueSchedule {
            start_minute: 23 * 60,
            stop_minute: Some(60),
            weekdays: [false, false, false, false, false, false, true],
            ..Default::default()
        };
        assert!(schedule.matches(6, 1390));
        assert!(schedule.matches(0, 59));
        assert!(!schedule.matches(0, 60));
        assert!(!schedule.matches(1, 59));
    }

    #[test]
    fn no_stop_time_lets_an_started_queue_run_until_it_empties() {
        let schedule = QueueSchedule {
            enabled: true,
            ..Default::default()
        };
        let mut queue = QueueScheduler::default();
        queue.advance(schedule, true, 0, 1439);
        assert!(queue.open);
        let schedule = QueueSchedule {
            start_minute: 480,
            ..schedule
        };
        queue.advance(schedule, true, 0, 1439);
        queue.advance(schedule, true, 1, 60);
        assert!(queue.open);
        queue.advance(schedule, false, 1, 61);
        assert!(!queue.open);
    }
}
