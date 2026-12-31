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
    fn GetUserDefaultGeoName(name: *mut u16, len: i32) -> i32;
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

/// [battery hours, battery Wh, plugged hours, plugged Wh, cost]
pub type Row = [f64; 5];

/// Turkish Excel wants ";" between cells and a decimal comma
fn format(first: &str, currency: &str, rows: &BTreeMap<String, Row>) -> String {
    let sep = text(",", ";");
    let header = text("battery hours,battery Wh (whole computer),plugged hours,plugged Wh (CPU+GPU only)",
                      "pilde saat;pilde Wh (tüm bilgisayar);prizde saat;prizde Wh (yalnızca CPU+GPU)");
    let unit = if currency.is_empty() { String::new() } else { format!(" ({currency})") };
    let cost = text("cost", "tutar");
    let mut out = format!("\u{feff}{first}{sep}{header}{sep}{cost}{unit}\r\n");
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
fn parse(csv: &str, price: f64) -> BTreeMap<String, Row> {
    let sep = if csv.lines().next().is_some_and(|h| h.contains(';')) { ';' } else { ',' };
    csv.lines().skip(1).filter_map(|line| {
        let mut parts = line.split(sep);
        let key = parts.next()?.to_string();
        let mut row = [0.0; 5];
        for value in &mut row[..4] {
            *value = parts.next()?.replace(',', ".").parse().ok()?;
        }
        // logs written before the cost column are priced at today's price
        row[4] = parts.next().and_then(|v| v.replace(',', ".").parse().ok())
            .unwrap_or((row[1] + row[3]) / 1000.0 * price);
        Some((key, row))
    }).collect()
}

fn months(days: &BTreeMap<String, Row>) -> BTreeMap<String, Row> {
    let mut out: BTreeMap<String, Row> = BTreeMap::new();
    for (day, row) in days {
        let total = out.entry(day.chars().take(7).collect()).or_default();
        for i in 0..5 {
            total[i] += row[i];
        }
    }
    out
}

/// Household price per kWh with taxes, by the Windows country setting: (country, price, currency).
/// Europe: Eurostat nrg_pc_204, first half of 2026, 2500-4999 kWh a year, national currency.
/// TR: low household tier, April 2026. GB: Ofgem cap, January-March 2027 (direct debit).
/// US: EIA residential average, September 2026.
#[rustfmt::skip]
const PRICES: &[(&str, f64, &str)] = &[
    ("AL", 11.4, "ALL"), ("AT", 0.326, "EUR"), ("BA", 0.1946, "BAM"), ("BE", 0.3575, "EUR"),
    ("BG", 0.1341, "EUR"), ("CY", 0.2688, "EUR"), ("CZ", 7.0108, "CZK"), ("DE", 0.3618, "EUR"),
    ("DK", 1.7748, "DKK"), ("EE", 0.2118, "EUR"), ("ES", 0.2509, "EUR"), ("FI", 0.2694, "EUR"),
    ("FR", 0.2485, "EUR"), ("GB", 0.3269, "GBP"), ("GE", 0.2292, "GEL"), ("GR", 0.2401, "EUR"),
    ("HR", 0.1816, "EUR"), ("HU", 42.4067, "HUF"), ("IE", 0.3871, "EUR"), ("IS", 29.98, "ISK"),
    ("IT", 0.3142, "EUR"), ("LI", 0.2742, "CHF"), ("LT", 0.2162, "EUR"), ("LU", 0.2023, "EUR"),
    ("LV", 0.2415, "EUR"), ("MD", 3.7645, "MDL"), ("ME", 0.1039, "EUR"), ("MK", 7.2057, "MKD"),
    ("MT", 0.1268, "EUR"), ("NL", 0.244, "EUR"), ("NO", 2.2262, "NOK"), ("PL", 1.2724, "PLN"),
    ("PT", 0.2367, "EUR"), ("RO", 1.4584, "RON"), ("RS", 14.0541, "RSD"), ("SE", 3.3038, "SEK"),
    ("SI", 0.2118, "EUR"), ("SK", 0.1985, "EUR"), ("TR", 3.24, "TL"), ("US", 0.1817, "USD"),
    ("XK", 0.0869, "EUR"),
];

/// Two-letter code of the country chosen in Windows. Nothing is looked up online.
fn country() -> String {
    let mut name = [0u16; 16];
    let n = unsafe { GetUserDefaultGeoName(name.as_mut_ptr(), 16) };
    String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize])
}

/// price.txt holds "0.30" or "0.30 EUR" and wins over the built-in price
fn parse_price(file: Option<&str>, country: &str) -> Option<(f64, String)> {
    let built_in = PRICES.iter().find(|p| p.0 == country);
    let own = file.and_then(|s| {
        let mut words = s.trim_start_matches('\u{feff}').split_whitespace();
        let price: f64 = words.next()?.replace(',', ".").parse().ok()?;
        (price.is_finite() && price > 0.0).then(|| {
            let currency = words.next().unwrap_or(built_in.map_or("", |p| p.2));
            (price, currency.to_string())
        })
    });
    own.or_else(|| built_in.map(|p| (p.1, p.2.to_string())))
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
        let price = fs::read_to_string(dir.join("price.txt")).ok();
        let price = parse_price(price.as_deref(), &country());
        let per_kwh = price.as_ref().map_or(0.0, |p| p.0);
        let (days, writable) = match fs::read_to_string(dir.join("daily.csv")) {
            Ok(text) => (parse(&text, per_kwh), true),
            Err(e) => (BTreeMap::new(), e.kind() == std::io::ErrorKind::NotFound),
        };
        Log { price, dir, days, writable, last: None, saved: None }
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
            // priced as it is used: a later price change doesn't rewrite the past
            row[4] += w * hours / 1000.0 * self.price.as_ref().map_or(0.0, |p| p.0);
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
            let currency = self.price.as_ref().map_or("", |p| &p.1);
            let temp = self.dir.join(format!("{name}.new"));
            if fs::write(&temp, format(first, currency, rows)).is_ok() {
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
            if let Some((_, currency)) = &self.price {
                // plugged in, the screen, disk and so on aren't measured: the real cost is higher
                let least = if row[2] > 0.0 { text("at least ", "en az ") } else { "" };
                out += &format!(", {least}{} {currency}", number(row[4], 2));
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
            let cost = self.price.as_ref().map_or(String::new(), |(_, currency)| {
                format!("  {}: {} {currency}\n", text("Cost", "Tutar"), number(row[4], 2))
            });
            out += &format!("{title}\n  {}: {} Wh, {} {}\n  {}: {} Wh, {} {}\n{cost}\n",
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
        log.days.insert("2026-12-30".into(), [1.0, 20.5, 2.0, 60.0, 0.25]);
        log.days.insert("2026-12-31".into(), [0.5, 10.0, 0.0, 0.0, 0.5]);
        log.save();
        log.save(); // var olan dosyanın üzerine de yazabilmeli
        assert_eq!(Log::open(dir.clone()).days, log.days);
        assert_eq!(months(&log.days)["2026-12"], [1.5, 30.5, 2.0, 60.0, 0.75]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_both_csv_forms_and_prices() {
        let row = [1.5, 2.0, 0.0, 3.25, 0.0];
        assert_eq!(parse("day,a,b,c,d,cost\r\nx,1.5,2,0,3.25,7.5\r\n", 3.0)["x"][4], 7.5);
        assert!((parse("day,a,b,c,d\r\nx,0,1000,0,1000\r\n", 3.0)["x"][4] - 6.0).abs() < 1e-9);
        assert_eq!(parse("day,a,b,c,d\r\nx,1.5,2,0,3.25\r\n", 0.0)["x"], row);
        assert_eq!(parse("gün;a;b;c;d\r\nx;1,5;2;0;3,25\r\n", 0.0)["x"], row);
        assert_eq!(parse_price(Some("0.30 EUR"), "US"), Some((0.30, "EUR".into())));
        assert_eq!(parse_price(Some("4,86"), "TR"), Some((4.86, "TL".into())));
        assert_eq!(parse_price(None, "TR"), Some((3.24, "TL".into())));
        assert_eq!(parse_price(Some("abc"), "JP"), None);
        assert_eq!(parse_price(None, "DE"), Some((0.3618, "EUR".into())));
        assert_eq!(parse_price(Some("31"), "JP"), Some((31.0, "".into())));
        assert_eq!(country().len(), 2);
    }
}
