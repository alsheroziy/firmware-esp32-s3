#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

impl Button {
    pub const ALL: [Button; 6] = [
        Button::Up,
        Button::Down,
        Button::Left,
        Button::Right,
        Button::Ok,
        Button::Back,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Button::Up => "UP",
            Button::Down => "DOWN",
            Button::Left => "LEFT",
            Button::Right => "RIGHT",
            Button::Ok => "OK",
            Button::Back => "BACK",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    Pressed,
    LongPressed,
    Released,
}

impl ButtonAction {
    pub const fn name(self) -> &'static str {
        match self {
            ButtonAction::Pressed => "press",
            ButtonAction::LongPressed => "long",
            ButtonAction::Released => "release",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonEvent {
    pub button: Button,
    pub action: ButtonAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebounceConfig {
    pub stable_ms: u32,
    pub long_press_ms: u32,
}

impl Default for DebounceConfig {
    fn default() -> Self {
        Self {
            stable_ms: 20,
            long_press_ms: 600,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Debouncer {
    config: DebounceConfig,
    stable: bool,
    candidate: bool,
    candidate_since: u32,
    pressed_at: u32,
    long_sent: bool,
}

impl Debouncer {
    pub const fn new(config: DebounceConfig) -> Self {
        Self {
            config,
            stable: false,
            candidate: false,
            candidate_since: 0,
            pressed_at: 0,
            long_sent: false,
        }
    }

    pub const fn is_pressed(&self) -> bool {
        self.stable
    }

    pub fn update(&mut self, raw_pressed: bool, now_ms: u32) -> Option<ButtonAction> {
        if raw_pressed != self.candidate {
            self.candidate = raw_pressed;
            self.candidate_since = now_ms;
        }

        if self.candidate != self.stable
            && now_ms.wrapping_sub(self.candidate_since) >= self.config.stable_ms
        {
            self.stable = self.candidate;
            return if self.stable {
                self.pressed_at = now_ms;
                self.long_sent = false;
                Some(ButtonAction::Pressed)
            } else {
                Some(ButtonAction::Released)
            };
        }

        if self.stable
            && !self.long_sent
            && now_ms.wrapping_sub(self.pressed_at) >= self.config.long_press_ms
        {
            self.long_sent = true;
            return Some(ButtonAction::LongPressed);
        }

        None
    }
}

impl Default for Debouncer {
    fn default() -> Self {
        Self::new(DebounceConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        d: &mut Debouncer,
        raw: bool,
        from: u32,
        to: u32,
        step: u32,
    ) -> Vec<(u32, ButtonAction)> {
        let mut out = Vec::new();
        let mut t = from;
        while t <= to {
            if let Some(a) = d.update(raw, t) {
                out.push((t, a));
            }
            t += step;
        }
        out
    }

    #[test]
    fn idle_produces_nothing() {
        let mut d = Debouncer::default();
        assert!(run(&mut d, false, 0, 1000, 5).is_empty());
        assert!(!d.is_pressed());
    }

    #[test]
    fn press_is_reported_after_stable_time() {
        let mut d = Debouncer::default();
        let ev = run(&mut d, true, 100, 130, 5);
        assert_eq!(ev, vec![(120, ButtonAction::Pressed)]);
        assert!(d.is_pressed());
    }

    #[test]
    fn bounce_shorter_than_stable_time_is_ignored() {
        let mut d = Debouncer::default();
        let mut events = Vec::new();
        for (i, t) in (0..60).step_by(5).enumerate() {
            if let Some(a) = d.update(i % 2 == 0, t) {
                events.push(a);
            }
        }
        assert!(events.is_empty());
        assert!(!d.is_pressed());
    }

    #[test]
    fn bounce_then_settle_reports_single_press() {
        let mut d = Debouncer::default();
        let mut events = Vec::new();
        for (t, raw) in [(0, true), (3, false), (6, true), (9, false), (12, true)] {
            if let Some(a) = d.update(raw, t) {
                events.push(a);
            }
        }
        events.extend(run(&mut d, true, 15, 100, 5).into_iter().map(|(_, a)| a));
        assert_eq!(events, vec![ButtonAction::Pressed]);
    }

    #[test]
    fn short_press_and_release() {
        let mut d = Debouncer::default();
        let mut ev = run(&mut d, true, 0, 200, 5);
        ev.extend(run(&mut d, false, 205, 300, 5));
        assert_eq!(
            ev,
            vec![(20, ButtonAction::Pressed), (225, ButtonAction::Released)]
        );
    }

    #[test]
    fn long_press_fires_once() {
        let mut d = Debouncer::default();
        let mut ev = run(&mut d, true, 0, 3000, 5);
        ev.extend(run(&mut d, false, 3005, 3100, 5));
        assert_eq!(
            ev,
            vec![
                (20, ButtonAction::Pressed),
                (620, ButtonAction::LongPressed),
                (3025, ButtonAction::Released),
            ]
        );
    }

    #[test]
    fn long_press_rearms_on_next_press() {
        let mut d = Debouncer::default();
        run(&mut d, true, 0, 1000, 5);
        run(&mut d, false, 1005, 1100, 5);
        let ev = run(&mut d, true, 1105, 1800, 5);
        assert_eq!(
            ev,
            vec![
                (1125, ButtonAction::Pressed),
                (1725, ButtonAction::LongPressed)
            ]
        );
    }

    #[test]
    fn survives_timer_wraparound() {
        let mut d = Debouncer::default();
        let start = u32::MAX - 10;
        let mut ev = Vec::new();
        let mut t = start;
        for _ in 0..10 {
            if let Some(a) = d.update(true, t) {
                ev.push(a);
            }
            t = t.wrapping_add(5);
        }
        assert_eq!(ev, vec![ButtonAction::Pressed]);
    }

    #[test]
    fn button_names_are_unique() {
        let mut names: Vec<_> = Button::ALL.iter().map(|b| b.name()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Button::ALL.len());
    }
}
