//! Strict, offline unit conversions for the calculator result.

mod clock;

pub enum Answer {
    Quantity(f64, &'static str),
    Clock(clock::Time),
}

impl Answer {
    pub fn format(self) -> String {
        match self {
            Self::Quantity(value, label) => format!("{} {label}", crate::calc::format(value)),
            Self::Clock(time) => time.format(),
        }
    }
}

pub fn parse(input: &str) -> Option<Answer> {
    let input = input.trim();
    let text = input.strip_prefix('=').unwrap_or(input).trim_start();
    if matches!(text.as_bytes(), [_, b':', ..] | [_, _, b':', ..]) {
        return clock::parse(text).map(Answer::Clock);
    }
    convert(text).map(|(value, label)| Answer::Quantity(value, label))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Length,
    Mass,
    Duration,
    Storage,
    Speed,
    Temperature,
    TransferRate,
    Area,
    Volume,
}

struct Unit {
    dimension: Dimension,
    label: &'static str,
    scale: f64,
}

fn unit(name: &str) -> Option<Unit> {
    use Dimension::*;
    // Keep storage prefixes case sensitive: "Mb" is not "MB".
    let (dimension, label, scale) = match name {
        "B" | "Б" => (Storage, "B", 1.),
        "KB" | "kB" | "КБ" => (Storage, "kB", 1e3),
        "MB" | "МБ" => (Storage, "MB", 1e6),
        "GB" | "ГБ" => (Storage, "GB", 1e9),
        "TB" | "ТБ" => (Storage, "TB", 1e12),
        "KiB" | "КиБ" => (Storage, "KiB", 1024.),
        "MiB" | "МиБ" => (Storage, "MiB", 1048576.),
        "GiB" | "ГиБ" => (Storage, "GiB", 1073741824.),
        "TiB" | "ТиБ" => (Storage, "TiB", 1099511627776.),
        "bps" | "bit/s" | "бит/с" => (TransferRate, "bps", 0.125),
        "kbps" | "Kbps" | "kbit/s" | "кбит/с" | "Кбит/с" => (TransferRate, "kbps", 125.),
        "Mbps" | "Mbit/s" | "Мбит/с" => (TransferRate, "Mbps", 125_000.),
        "Gbps" | "Gbit/s" | "Гбит/с" => (TransferRate, "Gbps", 125_000_000.),
        "B/s" | "Б/с" => (TransferRate, "B/s", 1.),
        "kB/s" | "KB/s" | "КБ/с" => (TransferRate, "kB/s", 1e3),
        "MB/s" | "МБ/с" => (TransferRate, "MB/s", 1e6),
        "GB/s" | "ГБ/с" => (TransferRate, "GB/s", 1e9),
        "KiB/s" | "КиБ/с" => (TransferRate, "KiB/s", 1024.),
        "MiB/s" | "МиБ/с" => (TransferRate, "MiB/s", 1_048_576.),
        "GiB/s" | "ГиБ/с" => (TransferRate, "GiB/s", 1_073_741_824.),
        _ => return physical_unit(&name.to_lowercase()),
    };
    Some(Unit {
        dimension,
        label,
        scale,
    })
}

fn physical_unit(name: &str) -> Option<Unit> {
    use Dimension::*;
    let (dimension, label, scale) = match name {
        "mm" | "мм" => (Length, "mm", 0.001),
        "cm" | "см" => (Length, "cm", 0.01),
        "m" | "м" => (Length, "m", 1.),
        "km" | "км" => (Length, "km", 1000.),
        "in" | "inch" | "inches" | "дюйм" | "дюймов" => (Length, "in", 0.0254),
        "ft" | "feet" | "foot" | "фут" | "футов" => (Length, "ft", 0.3048),
        "mi" | "mile" | "miles" | "миля" | "миль" => (Length, "mi", 1609.344),
        "g" | "г" => (Mass, "g", 0.001),
        "kg" | "кг" => (Mass, "kg", 1.),
        "lb" | "lbs" | "фунт" | "фунтов" => (Mass, "lb", 0.45359237),
        "oz" | "унция" | "унций" => (Mass, "oz", 0.028349523125),
        "ms" | "мс" => (Duration, "ms", 0.001),
        "s" | "sec" | "seconds" | "second" | "с" | "сек" | "секунда" | "секунды" | "секунд" => {
            (Duration, "s", 1.)
        }
        "min" | "mins" | "minute" | "minutes" | "мин" | "минута" | "минуты" | "минут" => {
            (Duration, "min", 60.)
        }
        "h" | "hr" | "hrs" | "hour" | "hours" | "ч" | "час" | "часа" | "часов" | "часы" => {
            (Duration, "h", 3600.)
        }
        "d" | "day" | "days" | "дней" | "д" | "день" | "дня" | "дни" | "сутки" | "суток" => {
            (Duration, "d", 86400.)
        }
        "wk" | "week" | "weeks" | "нед" | "неделя" | "недели" | "недель" => {
            (Duration, "wk", 604800.)
        }
        "km/h" | "км/ч" => (Speed, "km/h", 1.),
        "m/s" | "м/с" => (Speed, "m/s", 3.6),
        "mph" => (Speed, "mph", 1.609344),
        "°c" | "c" | "°с" => (Temperature, "°C", 1.),
        "°f" | "f" => (Temperature, "°F", 5. / 9.),
        _ => return area_or_volume(name),
    };
    Some(Unit {
        dimension,
        label,
        scale,
    })
}

fn area_or_volume(name: &str) -> Option<Unit> {
    use Dimension::*;
    let (dimension, label, scale) = match name {
        "cm²" | "cm2" | "см²" | "см2" => (Area, "cm²", 0.0001),
        "m²" | "m2" | "м²" | "м2" => (Area, "m²", 1.),
        "km²" | "km2" | "км²" | "км2" => (Area, "km²", 1e6),
        "ft²" | "ft2" | "sqft" => (Area, "ft²", 0.09290304),
        "ha" | "hectare" | "hectares" | "га" | "гектар" | "гектара" | "гектаров" => {
            (Area, "ha", 1e4)
        }
        "acre" | "acres" | "акр" | "акра" | "акров" => (Area, "acre", 4046.8564224),
        "ml" | "мл" => (Volume, "mL", 0.001),
        "l" | "liter" | "liters" | "litre" | "litres" | "л" | "литр" | "литра" | "литров" => {
            (Volume, "L", 1.)
        }
        "cm³" | "cm3" | "см³" | "см3" => (Volume, "cm³", 0.001),
        "m³" | "m3" | "м³" | "м3" => (Volume, "m³", 1000.),
        _ => return None,
    };
    Some(Unit {
        dimension,
        label,
        scale,
    })
}

impl Unit {
    fn offset(&self) -> f64 {
        if self.label == "°F" { 32. } else { 0. }
    }
}

/// Require a complete number, unit, relation and unit (e.g. `1.5 km to mi`).
fn convert(text: &str) -> Option<(f64, &'static str)> {
    let end = text.find(|c: char| !c.is_ascii_digit() && !matches!(c, '+' | '-' | '.' | ','))?;
    if end == 0 {
        return None;
    }
    let number = &text[..end];
    let value = if number.contains(',') {
        number.replace(',', ".").parse::<f64>().ok()?
    } else {
        number.parse::<f64>().ok()?
    };
    let mut terms = text[end..].split_whitespace();
    let source = terms.next()?;
    if !relation(terms.next()?) {
        return None;
    }
    let from = unit(source)?;
    let to = unit(terms.next()?)?;
    if from.dimension != to.dimension || terms.next().is_some() {
        return None;
    }
    let answer = (value - from.offset()) * (from.scale / to.scale) + to.offset();
    answer.is_finite().then_some((answer, to.label))
}

fn relation(text: &str) -> bool {
    text.eq_ignore_ascii_case("to")
        || text.eq_ignore_ascii_case("in")
        || matches!(text, "в" | "В" | "→")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_metric_imperial_temperature_duration_and_storage() {
        for (query, expected, unit) in [
            ("1,5 км в м", 1500., "m"),
            ("1 mi to km", 1.609344, "km"),
            ("= 12 in to ft", 1., "ft"),
            ("1 lb to kg", 0.45359237, "kg"),
            ("-40°C to °F", -40., "°F"),
            ("32 F in C", 0., "°C"),
            ("100 °C в °F", 212., "°F"),
            ("2 ч в мин", 120., "min"),
            ("1 GiB to MiB", 1024., "MiB"),
            ("1 ГБ в МБ", 1000., "MB"),
            ("36 км/ч в м/с", 10., "m/s"),
            ("1 mph to km/h", 1.609344, "km/h"),
            ("1 cm to mm", 10., "mm"),
            ("1 oz to g", 28.349523125, "g"),
            ("1 d to h", 24., "h"),
            ("1 с в мс", 1000., "ms"),
            ("1 TB to GB", 1000., "GB"),
            ("1 TiB to KiB", 1073741824., "KiB"),
            ("1 kB to B", 1000., "B"),
            ("1 week in days", 7., "d"),
            ("3 часа в минуты", 180., "min"),
            ("90 секунд в мин", 1.5, "min"),
            ("= 2,5 литра в мл", 2500., "mL"),
            ("1 L in cm³", 1000., "cm³"),
            ("1 м² в см2", 10000., "cm²"),
            ("1 km2 to ha", 100., "ha"),
            ("1 акр в га", 0.40468564224, "ha"),
            ("1 Gbps to MB/s", 125., "MB/s"),
            ("1 Гбит/с в Мбит/с", 1000., "Mbps"),
            ("1,25 MB/s in kbps", 10000., "kbps"),
            ("1 MB/s to KiB/s", 976.5625, "KiB/s"),
            ("8 Mbps to B/s", 1000000., "B/s"),
            ("1 GiB/s in MiB/s", 1024., "MiB/s"),
        ] {
            let Some(Answer::Quantity(value, label)) = parse(query) else {
                panic!("{query}");
            };
            assert_eq!(label, unit);
            assert!((value - expected).abs() < 1e-9, "{query}: {value}");
        }
    }

    #[test]
    fn rejects_mixed_dimensions_ambiguous_searches_and_malformed_queries() {
        for input in [
            "",
            "km to ft",
            "5 km",
            "4 kg in m",
            "5 ft to mp3",
            "1 GB to MB notes",
            "inf kg in g",
            "1.3,1 lb to g",
            "12+5",
            "convert 1 km to m",
            "20 °C in kg",
            "1 km km to m",
            "1 Mb in MB",
            "1 GB in MB/s",
            "1 м в м²",
            "1 м² в м³",
            "1 mb/s to Mb/s",
            "1 mph in Mbps",
        ] {
            assert!(parse(input).is_none(), "{input}");
        }
    }
}
