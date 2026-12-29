//! Physical item columns, placement and keyboard matching shared by all menu owners.
use std::{
    ops::Range,
    time::{Duration, Instant},
};

/// Flip before clamping. A menu near an edge should leave its button and
/// pointer exposed. If neither side fits, use the larger free space.
pub(crate) fn side(area: Range<i32>, size: i32, anchor: i32, before: bool) -> i32 {
    let first = anchor - area.start;
    let last = area.end - anchor;
    let before = match (first >= size, last >= size) {
        (true, true) => before,
        (false, false) => first >= last,
        (fits, _) => fits,
    };
    (if before { anchor - size } else { anchor })
        .clamp(area.start, (area.end - size).max(area.start))
}

/// A single grid for every row. Reserve only the columns in use.
pub(crate) struct Columns {
    pub mark: f32,
    pub icon: f32,
    pub icon_size: f32,
    pub text: f32,
    pub right: f32,
    pub min: f32,
    pub max: f32,
}

impl Columns {
    pub fn new(scale: f32, checks: bool, icons: bool) -> Self {
        let px = |dip: f32| (dip * scale).round();
        let mark = px(11.);
        let icon = if checks { mark + px(19.) } else { px(13.) };
        Self {
            mark,
            icon,
            icon_size: px(17.),
            text: if icons { icon + px(24.) } else { icon },
            right: px(13.),
            min: px(216.),
            max: px(420.),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Match {
    None,
    Focus(usize),
    Activate(usize),
}

#[derive(Default)]
pub(crate) struct TypeAhead {
    prefix: String,
    last: Option<Instant>,
}

impl TypeAhead {
    /// Explicit accelerators still work, but a prefix without one only focuses
    /// the item. Repeating an initial cycles through enabled rows.
    pub fn find<'a, T>(
        &mut self,
        typed: char,
        hot: Option<usize>,
        now: Instant,
        rows: &'a [T],
        enabled: impl Fn(&'a T) -> Option<(&'a str, Option<char>)>,
    ) -> Match {
        if typed.is_control() || typed.is_whitespace() || rows.is_empty() {
            return Match::None;
        }
        let ch = typed.to_lowercase().next().unwrap_or(typed);
        if self
            .last
            .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(700))
        {
            self.prefix.clear();
        }
        self.last = Some(now);
        let start = hot.map_or(0, |i| (i + 1) % rows.len());
        let next = (start..rows.len()).chain(0..start);
        if self.prefix.is_empty() {
            let mut shortcuts = next
                .clone()
                .filter(|&i| enabled(&rows[i]).is_some_and(|(_, key)| key == Some(ch)));
            if let Some(first) = shortcuts.next() {
                return if shortcuts.next().is_some() {
                    Match::Focus(first)
                } else {
                    Match::Activate(first)
                };
            }
        }
        let mut candidate = self.prefix.clone();
        candidate.push(ch);
        let matches = |index: usize, prefix: &str| {
            enabled(&rows[index]).is_some_and(|(label, _)| label.starts_with(prefix))
        };
        // Extending a prefix must not skip the current result. An invalid
        // prefix can begin another search but cannot run a destructive action.
        if candidate.len() <= 96
            && let Some(i) = hot
                .into_iter()
                .chain(next.clone())
                .find(|&i| matches(i, &candidate))
        {
            self.prefix = candidate;
            return Match::Focus(i);
        }
        self.prefix.clear();
        self.prefix.push(ch);
        if let Some(i) = next.into_iter().find(|&i| matches(i, &self.prefix)) {
            return Match::Focus(i);
        }
        self.prefix.clear();
        Match::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_does_not_cover_the_trigger_if_the_other_side_fits() {
        for anchor in -1240..=20 {
            for before in [true, false] {
                let start = side(-1190..-10, 290, anchor, before);
                assert!(start >= -1190 && start + 290 <= -10);
                assert!(start >= anchor || start + 290 <= anchor);
            }
        }
        assert_eq!(side(30..750, 240, 460, true), 220);
        assert_eq!(side(30..750, 240, 460, false), 460);
        assert_eq!(side(30..750, 240, 700, false), 460);
        assert_eq!(side(30..750, 710, 60, true), 40);
        assert_eq!(side(30..750, 710, 660, false), 30);
    }

    #[test]
    fn check_and_swatch_are_distinct_at_every_dpi() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            let layout = Columns::new(scale, true, true);
            assert!(layout.mark + (13.5 * scale).round() < layout.icon);
            assert!(layout.icon + layout.icon_size < layout.text);
            assert!(layout.text + layout.right + 64.0 * scale <= layout.min);
            assert!(layout.max > layout.min);
            let plain = Columns::new(scale, false, false);
            assert!(plain.text < layout.icon);
            assert_eq!(plain.text, plain.right);
        }
    }

    #[test]
    fn keyboard_search_matches_labels_without_activating_them() {
        let options = [
            ("закрыть", Some('з'), false),
            ("закрепить", None, true),
            ("показать", Some('п'), true),
            ("завершить", None, true),
            ("настройки", Some('н'), true),
            ("найти", Some('н'), true),
        ];
        let mut query = TypeAhead::default();
        let now = Instant::now();
        let mut key = |ch, current, millis| {
            query.find(
                ch,
                current,
                now + Duration::from_millis(millis),
                &options,
                |row| row.2.then_some((row.0, row.1)),
            )
        };
        assert_eq!(key('З', None, 0), Match::Focus(1));
        assert_eq!(key('З', Some(1), 90), Match::Focus(3));
        assert_eq!(key('а', Some(3), 110), Match::Focus(3));
        assert_eq!(key('к', Some(3), 145), Match::Focus(1));
        assert_eq!(key('р', Some(1), 250), Match::Focus(1));
        assert_eq!(key('н', Some(1), 1100), Match::Focus(4));
        assert_eq!(key('н', Some(4), 1150), Match::Focus(5));
        assert_eq!(key('п', Some(5), 2000), Match::Activate(2));
        assert_eq!(key('э', Some(5), 2200), Match::None);
    }
}
