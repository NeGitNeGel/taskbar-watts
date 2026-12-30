//! Daily and monthly energy log. Readings on battery (the whole computer) and
//! plugged in (processor and graphics card only) are kept in separate columns.
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    rest: [u16; 4],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(time: *mut SystemTime);
    fn GetUserDefaultUILanguage() -> u16;
}

/// Turkish if Windows is in Turkish, English otherwise.
pub fn turkish() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x1F }
}

pub fn text(en: &'static str, tr: &'static str) -> &'static str {
    if turkish() { tr } else { en }
}

/// A number as this language writes it
fn number(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");
    if turkish() { s.replace('.', ",") } else { s }
}

fn today() -> String {
    let mut t = SystemTime::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
}

/// [battery hours, battery Wh, plugged hours, plugged Wh]
pub type Row = [f64; 4];

/// Turkish Excel wants ";" between cells and a decimal comma
fn format(first: &str, rows: &BTreeMap<String, Row>) -> String {
    let sep = text(",", ";");
    let header = text("battery hours,battery Wh (whole computer),plugged hours,plugged Wh (CPU+GPU only)",
                      "pilde saat;pilde Wh (tüm bilgisayar);prizde saat;prizde Wh (yalnızca CPU+GPU)");
    let mut out = format!("\u{feff}{first}{sep}{header}\r\n");
    for (key, row) in rows {
        out += key;
        for value in row {
            out += sep;
            out += &number(*value, 3);
        }
        out += "\r\n";
    }
    out
}

/// Reads either form, so the log survives a change of the Windows language
fn parse(csv: &str) -> BTreeMap<String, Row> {
    let sep = if csv.lines().next().is_some_and(|h| h.contains(';')) { ';' } else { ',' };
    csv.lines().skip(1).filter_map(|line| {
        let mut parts = line.split(sep);
        let key = parts.next()?.to_string();
        let mut row = [0.0; 4];
        for value in &mut row {
            *value = parts.next()?.replace(',', ".").parse().ok()?;
        }
        Some((key, row))
    }).collect()
}

fn months(days: &BTreeMap<String, Row>) -> BTreeMap<String, Row> {
    let mut out: BTreeMap<String, Row> = BTreeMap::new();
    for (day, row) in days {
        let total = out.entry(day.chars().take(7).collect()).or_default();
        for i in 0..4 {
            total[i] += row[i];
        }
    }
    out
}

/// Turkish household price per kWh, low tier, taxes included (April 2026)
const TURKISH_PRICE: f64 = 3.24;

/// price.txt holds "3.24" or "0.30 EUR". Without it only Turkish Windows has a price.
fn parse_price(file: Option<&str>, turkish: bool) -> Option<(f64, String)> {
    let currency = if turkish { "TL" } else { "" };
    let own = file.and_then(|s| {
        let mut words = s.trim_start_matches('\u{feff}').split_whitespace();
        let price: f64 = words.next()?.replace(',', ".").parse().ok()?;
        (price.is_finite() && price > 0.0)
            .then(|| (price, words.next().unwrap_or(currency).to_string()))
    });
    own.or_else(|| turkish.then(|| (TURKISH_PRICE, currency.to_string())))
}

pub struct Log {
    dir: PathBuf,
    price: Option<(f64, String)>,
    days: BTreeMap<String, Row>,
    /// dosya var ama okunamadıysa üzerine yazma
    writable: bool,
    last: Option<Instant>,
    saved: Option<Instant>,
}

impl Log {
    pub fn open(dir: PathBuf) -> Log {
        let (days, writable) = match fs::read_to_string(dir.join("daily.csv")) {
            Ok(text) => (parse(&text), true),
            Err(e) => (BTreeMap::new(), e.kind() == std::io::ErrorKind::NotFound),
        };
        let price = fs::read_to_string(dir.join("price.txt")).ok();
        Log { price: parse_price(price.as_deref(), turkish()), dir, days, writable, last: None, saved: None }
    }

    pub fn add(&mut self, watt: Option<f64>, battery: bool) {
        let now = Instant::now();
        let elapsed = self.last.replace(now).map_or(Duration::ZERO, |last| now - last);
        // uzun boşluk (uyku, takılma) ölçülmemiştir, sayılmaz
        if let Some(w) = watt.filter(|_| elapsed < Duration::from_secs(10)) {
            let hours = elapsed.as_secs_f64() / 3600.0;
            let row = self.days.entry(today()).or_default();
            let i = if battery { 0 } else { 2 };
            row[i] += hours;
            row[i + 1] += w * hours;
        }
        if self.saved.map_or(true, |s| now - s >= Duration::from_secs(300)) {
            self.save();
        }
    }

    pub fn save(&mut self) {
        if !self.writable || self.days.is_empty() {
            return;
        }
        self.saved = Some(Instant::now());
        for (name, first, rows) in [("daily.csv", text("day", "gün"), &self.days),
                                    ("monthly.csv", text("month", "ay"), &months(&self.days))] {
            // geçici dosyaya yazıp değiştir: elektrik kesilirse eski günlük bozulmaz.
            // Dosya Excel'de açıksa bu sefer atlanır, veri bellekte durur.
            let temp = self.dir.join(format!("{name}.new"));
            if fs::write(&temp, format(first, rows)).is_ok() {
                let _ = fs::rename(&temp, self.dir.join(name));
            }
        }
    }

    /// Today's and this month's (title, row)
    fn periods(&self) -> [(&'static str, Row); 2] {
        let day = today();
        let month: String = day.chars().take(7).collect();
        [(text("Today", "Bugün"), self.days.get(&day).copied().unwrap_or_default()),
         (text("This month", "Bu ay"), months(&self.days).get(&month).copied().unwrap_or_default())]
    }

    /// The text shown when the pointer rests on the number
    pub fn tip(&self) -> String {
        let mut out = String::new();
        for (title, row) in self.periods() {
            let kwh = (row[1] + row[3]) / 1000.0;
            out += &format!("{title}: {} kWh", number(kwh, 3));
            if let Some((price, currency)) = &self.price {
                // plugged in, the screen, disk and so on aren't measured: the real cost is higher
                let least = if row[2] > 0.0 { text("at least ", "en az ") } else { "" };
                out += &format!(", {least}{} {currency}", number(kwh * price, 2));
            }
            out += "\n";
        }
        let today = self.periods()[0].1;
        let hours = today[0] + today[2];
        out += &format!("{}: {} {} {} {}", text("Measured", "Ölçülen süre"),
                        hours as u32, text("h", "sa"),
                        (hours.fract() * 60.0) as u32, text("min", "dk"));
        match &self.price {
            Some((price, currency)) => out += &format!("\n{}: {} {currency}/kWh",
                text("Price", "Birim fiyat"), number(*price, 2)),
            None => out += "\nPut your price per kWh in price.txt to see the cost",
        }
        out
    }

    pub fn summary(&self) -> String {
        let mut out = String::new();
        for (title, row) in self.periods() {
            out += &format!("{title}\n  {}: {} Wh, {} {}\n  {}: {} Wh, {} {}\n\n",
                text("On battery (whole computer)", "Pilde (tüm bilgisayar)"),
                number(row[1], 1), number(row[0], 1), text("h", "saat"),
                text("Plugged in (CPU+GPU only)", "Prizde (yalnızca CPU+GPU)"),
                number(row[3], 1), number(row[2], 1), text("h", "saat"));
        }
        out + &format!("{}: {}\ndaily.csv, monthly.csv",
                       text("Files", "Dosyalar"), self.dir.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_reloads_and_sums_months() {
        let dir = std::env::temp_dir().join(format!("taskbar-watts-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut log = Log::open(dir.clone());
        log.days.insert("2026-12-30".into(), [1.0, 20.5, 2.0, 60.0]);
        log.days.insert("2026-12-31".into(), [0.5, 10.0, 0.0, 0.0]);
        log.save();
        log.save(); // var olan dosyanın üzerine de yazabilmeli
        assert_eq!(Log::open(dir.clone()).days, log.days);
        assert_eq!(months(&log.days)["2026-12"], [1.5, 30.5, 2.0, 60.0]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_both_csv_forms_and_prices() {
        let row = [1.5, 2.0, 0.0, 3.25];
        assert_eq!(parse("day,a,b,c,d\r\nx,1.5,2,0,3.25\r\n")["x"], row);
        assert_eq!(parse("gün;a;b;c;d\r\nx;1,5;2;0;3,25\r\n")["x"], row);
        assert_eq!(parse_price(Some("0.30 EUR"), false), Some((0.30, "EUR".into())));
        assert_eq!(parse_price(Some("4,86"), true), Some((4.86, "TL".into())));
        assert_eq!(parse_price(None, true), Some((3.24, "TL".into())));
        assert_eq!(parse_price(Some("abc"), false), None);
    }
}
