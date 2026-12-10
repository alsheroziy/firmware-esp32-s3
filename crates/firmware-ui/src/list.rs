#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListState {
    pub selected: usize,
    pub scroll: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListChange {
    None,
    Rows { old: usize, new: usize },
    Scrolled,
}

impl ListState {
    pub fn move_by(&mut self, delta: i32, len: usize, visible: usize) -> ListChange {
        if len == 0 {
            return ListChange::None;
        }
        let old = self.selected;
        let new = (old as i32 + delta).rem_euclid(len as i32) as usize;
        if new == old {
            return ListChange::None;
        }
        self.selected = new;

        let old_scroll = self.scroll;
        if new < self.scroll {
            self.scroll = new;
        } else if new >= self.scroll + visible {
            self.scroll = new + 1 - visible;
        }

        if self.scroll != old_scroll {
            ListChange::Scrolled
        } else {
            ListChange::Rows { old, new }
        }
    }

    pub fn slot_of(&self, index: usize, visible: usize) -> Option<usize> {
        (index >= self.scroll && index < self.scroll + visible).then(|| index - self.scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VISIBLE_ROWS: usize = 7;

    #[test]
    fn moves_within_view_report_rows() {
        let mut s = ListState::default();
        assert_eq!(
            s.move_by(1, 5, VISIBLE_ROWS),
            ListChange::Rows { old: 0, new: 1 }
        );
        assert_eq!(s.selected, 1);
        assert_eq!(s.scroll, 0);
    }

    #[test]
    fn wraps_both_ways() {
        let mut s = ListState::default();
        s.move_by(-1, 5, VISIBLE_ROWS);
        assert_eq!(s.selected, 4);
        s.move_by(1, 5, VISIBLE_ROWS);
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn scrolls_when_leaving_view() {
        let len = VISIBLE_ROWS + 2;
        let mut s = ListState::default();
        for _ in 0..VISIBLE_ROWS - 1 {
            assert!(matches!(
                s.move_by(1, len, VISIBLE_ROWS),
                ListChange::Rows { .. }
            ));
        }
        assert_eq!(s.move_by(1, len, VISIBLE_ROWS), ListChange::Scrolled);
        assert_eq!(s.scroll, 1);
        assert_eq!(s.slot_of(s.selected, VISIBLE_ROWS), Some(VISIBLE_ROWS - 1));

        assert_eq!(
            s.move_by(-(s.selected as i32), len, VISIBLE_ROWS),
            ListChange::Scrolled
        );
        assert_eq!((s.selected, s.scroll), (0, 0));
    }

    #[test]
    fn wrap_to_end_scrolls_to_bottom() {
        let len = VISIBLE_ROWS + 3;
        let mut s = ListState::default();
        assert_eq!(s.move_by(-1, len, VISIBLE_ROWS), ListChange::Scrolled);
        assert_eq!(s.selected, len - 1);
        assert_eq!(s.scroll, len - VISIBLE_ROWS);
    }

    #[test]
    fn single_item_and_empty_lists_do_nothing() {
        let mut s = ListState::default();
        assert_eq!(s.move_by(1, 1, VISIBLE_ROWS), ListChange::None);
        assert_eq!(s.move_by(1, 0, VISIBLE_ROWS), ListChange::None);
    }
}
