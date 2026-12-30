//! Wall-clock conversions with explicit offsets only. A city name would require
//! a date and a time-zone database to account for daylight saving.

pub struct Time {
    minutes: i32,
    offset: i32,
}

impl Time {
    pub fn format(&self) -> String {
        let day = self.minutes.div_euclid(1440);
        let minute = self.minutes.rem_euclid(1440);
        let mut result = format!("{:02}:{:02} UTC", minute / 60, minute % 60);
        let (hours, minutes) = (self.offset.abs() / 60, self.offset.abs() % 60);
        if self.offset != 0 {
            result.push(if self.offset < 0 { '-' } else { '+' });
            result.push_str(&if minutes == 0 {
                hours.to_string()
            } else {
                format!("{hours:02}:{minutes:02}")
            });
        }
        if day != 0 {
            result.push_str(&format!(" ({day:+})"));
        }
        result
    }
}

pub fn parse(input: &str) -> Option<Time> {
    let mut parts = input.split_whitespace();
    let at = hm(parts.next()?, true)?;
    let source = offset(parts.next()?)?;
    if !super::relation(parts.next()?) {
        return None;
    }
    let target = offset(parts.next()?)?;
    parts.next().is_none().then_some(Time {
        minutes: at - source + target,
        offset: target,
    })
}

fn hm(input: &str, require_minutes: bool) -> Option<i32> {
    let (hours, minutes) = match input.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h, m),
        None if !require_minutes => (input, "00"),
        _ => return None,
    };
    if !(1..=2).contains(&hours.len())
        || !hours
            .bytes()
            .chain(minutes.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let (h, m) = (hours.parse::<i32>().ok()?, minutes.parse::<i32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn offset(text: &str) -> Option<i32> {
    let (prefix, rest) = text.split_at_checked(3)?;
    if !prefix.eq_ignore_ascii_case("UTC") {
        return None;
    }
    let minutes = match rest.as_bytes().first() {
        None => 0,
        Some(b'+') => hm(&rest[1..], false)?,
        Some(b'-') => -hm(&rest[1..], false)?,
        _ => return None,
    };
    (-720..=840).contains(&minutes).then_some(minutes)
}
