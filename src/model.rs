use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub const OUTER: f32 = 202.;
pub const INNER: f32 = 76.;
pub const LIFT: f32 = 4.;
pub const HALF: f32 = 332.;
pub const HOME: usize = 4;
pub const MAX: usize = 12;
#[derive(Clone, Default)]
pub struct Slot {
    pub kind: String,
    pub title: String,
    pub targets: Vec<usize>,
}
impl Slot {
    pub fn branch(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "open" | "recent" | "frequent" | "group" | "settings" | "pins"
        )
    }
    pub fn glyph(&self) -> &'static str {
        match self.kind.as_str() {
            "open" => "\u{e737}",
            "recent" => "\u{e81c}",
            "frequent" => "\u{e735}",
            "group" => "\u{e8b7}",
            "settings" => "\u{e713}",
            "pins" => "\u{e718}",
            _ => "\u{e710}",
        }
    }
}
pub struct Layout {
    pub slots: Vec<Slot>,
    pub scale: f32,
    pub accent: u32,
    pub opacity: u32,
    pub icon: f32,
    pub motion: bool,
    pub pop: f32,
    pub speed: f32,
    pub key: u32,
    pub cap: usize,
}
impl Layout {
    pub fn read(file: &Path, lib: &mut Library) -> Self {
        let mut cfg = Self {
            slots: Vec::new(),
            scale: 1.,
            accent: 0xffb59af2,
            opacity: 213,
            icon: 45.,
            motion: true,
            pop: 14.,
            speed: 1.,
            key: 32,
            cap: 6,
        };
        let data = fs::read_to_string(file).unwrap_or_default();
        let mut rows = data.lines();
        let header: Vec<_> = rows.next().unwrap_or("").split('\t').collect();
        if header.first() == Some(&"wheel1") && header.len() == 11 {
            let number = |i: usize, lo: u32, hi: u32, default: u32| {
                header[i].parse::<u32>().unwrap_or(default).clamp(lo, hi)
            };
            let count = number(1, 4, 12, 8) as usize;
            cfg.scale = number(2, 65, 130, 100) as f32 / 100.;
            cfg.accent = 0xff000000 | u32::from_str_radix(header[3], 16).unwrap_or(cfg.accent);
            cfg.opacity = (number(4, 35, 100, 84) * 255 + 50) / 100;
            cfg.icon = number(5, 28, 54, 45) as f32;
            cfg.motion = header[6] != "0";
            cfg.pop = number(7, 0, 18, 14) as f32;
            cfg.speed = number(8, 50, 175, 100) as f32 / 100.;
            cfg.key = number(9, 32, 90, 32);
            if cfg.key < 65 {
                cfg.key = 32;
            }
            cfg.cap = number(10, 3, 6, 6) as usize;
            for row in rows.take(count) {
                let mut fields = row.split('\t');
                let kind = fields.next().unwrap_or("empty").to_owned();
                let title = fields.next().unwrap_or("").chars().take(60).collect();
                let mut targets = vec![];
                for path in fields.take(60) {
                    if let Some(id) = lib.ensure(path) {
                        targets.push(id)
                    }
                }
                cfg.slots.push(Slot {
                    kind,
                    title,
                    targets,
                });
            }
            if cfg.slots.len() == count {
                return cfg;
            }
        }
        cfg.slots.clear();
        for (kind, title, pin) in [
            ("app", "", 0),
            ("app", "", 1),
            ("settings", "Settings", 0),
            ("app", "", 2),
            ("app", "", 5),
            ("frequent", "Most used", 0),
            ("open", "Open", 0),
            ("recent", "Recent", 0),
        ] {
            cfg.slots.push(Slot {
                kind: if kind == "app" && lib.apps[lib.pins[pin]].path.is_empty() {
                    "empty"
                } else {
                    kind
                }
                .into(),
                title: title.into(),
                targets: if kind == "app" {
                    vec![lib.pins[pin]]
                } else {
                    vec![]
                },
            })
        }
        cfg
    }
}
// The outer row shares the wheel's center, including its angular hit targets.
pub const FAN_IN: f32 = OUTER + LIFT + 6.;
pub const FAN_OUT: f32 = 294.;
pub const CAP: usize = 6;
pub const STEP: f32 = 13.5;
pub fn fan_angle(slot: usize, i: usize, n: usize, t: f32, slots: usize) -> f32 {
    slot as f32 * (360. / slots as f32) - 90. + (i as f32 - (n as f32 - 1.) * 0.5) * STEP * t
}
pub fn fan_xy(
    slot: usize,
    i: usize,
    n: usize,
    t: f32,
    weights: &[f32; CAP],
    slots: usize,
) -> (f32, f32) {
    let mut a = fan_angle(slot, i, n, t, slots);
    for (j, w) in weights.iter().enumerate() {
        let delta = i as f32 - j as f32;
        if i != j {
            a += 2.35 * w / delta;
        }
    }
    let r = 158. + (95. + 8. * weights[i]) * t;
    (r * a.to_radians().cos(), r * a.to_radians().sin())
}
// Hit targets stay still while the images move beneath the pointer.
pub fn fan_hit(slot: usize, x: f32, y: f32, n: usize, slots: usize) -> Option<usize> {
    if !(FAN_IN..=FAN_OUT + LIFT).contains(&x.hypot(y)) {
        return None;
    }
    let a = y.atan2(x).to_degrees();
    (0..n).find(|&i| {
        ((a - fan_angle(slot, i, n, 1., slots) + 180.).rem_euclid(360.) - 180.).abs() < STEP * 0.5
    })
}
pub const TABS: [&str; 4] = ["Pinned", "Recent", "Most used", "Open"];
pub const TOOLS: [(&str, &str, &str); CAP] = [
    ("\u{e701}", "Wi-Fi", "ms-settings:network-wifi"),
    ("\u{e767}", "Sound", "ms-settings:sound"),
    ("\u{e702}", "Bluetooth", "ms-settings:bluetooth"),
    ("\u{e7f4}", "Display", "ms-settings:display"),
    ("\u{e7ed}", "Notifications", "ms-settings:notifications"),
    ("\u{e790}", "Personalize", "ms-settings:personalization"),
];

#[derive(Clone)]
pub struct App {
    pub name: String,
    pub path: String,
    pub glyph: String,
    pub days: [u16; 28],
    pub last: u64,
}
impl App {
    fn named(name: &str, path: &str) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            glyph: "\u{e8a5}".into(),
            last: 0,
            days: [0; 28],
        }
    }

    fn score(&self) -> f64 {
        self.days
            .iter()
            .enumerate()
            .map(|(i, n)| *n as f64 * (-(i as f64) / 7.).exp2())
            .sum()
    }
    pub fn record(&mut self, now: u64) {
        self.age(now);
        if self.last == 0 || now.saturating_sub(self.last) >= 60 {
            self.days[0] = self.days[0].saturating_add(1)
        }
        self.last = now;
    }
    fn age(&mut self, now: u64) {
        let gap = (now / 86400).saturating_sub(self.last / 86400).min(28) as usize;
        self.days.rotate_right(gap);
        self.days[..gap].fill(0);
        if gap == 28 {
            self.last = 0
        }
    }
}
pub struct Library {
    pub apps: Vec<App>,
    pub pins: [usize; 8],
    pub history: bool,
}
fn shortcuts(dir: &Path, apps: &mut Vec<App>) {
    let Ok(list) = fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let p = e.path();
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() && !t.is_symlink() {
            shortcuts(&p, apps)
        } else if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk")) {
            let name = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let lower = name.to_lowercase();
            if lower.contains("uninstall") || lower.contains("remove ") {
                continue;
            }
            apps.push(App {
                name,
                path: p.to_string_lossy().into_owned(),
                glyph: "\u{e8a5}".into(),
                last: 0,
                days: [0; 28],
            });
        }
    }
}
impl Library {
    pub fn ensure(&mut self, path: &str) -> Option<usize> {
        if path.is_empty() {
            return None;
        }
        if let Some(i) = self
            .apps
            .iter()
            .position(|a| a.path.eq_ignore_ascii_case(path))
        {
            return Some(i);
        }
        let p = Path::new(path);
        if !((p.is_absolute() && !path.starts_with('\\'))
            || path.starts_with("ms-settings:")
            || path.starts_with("shell:AppsFolder\\"))
        {
            return None;
        }
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or(path);
        self.apps.push(App::named(name, path));
        Some(self.apps.len() - 1)
    }
    pub fn load(file: &Path, now: u64) -> Self {
        let mut apps = Vec::new();
        if let Ok(catalog) = fs::read_to_string(file.with_file_name("catalog.tsv")) {
            for line in catalog.lines() {
                if let Some((name, path)) = line.split_once('\t') {
                    if path.starts_with("shell:AppsFolder\\") && !name.is_empty() {
                        apps.push(App::named(name, path))
                    }
                }
            }
        }
        for root in ["APPDATA", "ProgramData"] {
            if let Some(p) = std::env::var_os(root) {
                shortcuts(
                    &PathBuf::from(p).join("Microsoft/Windows/Start Menu/Programs"),
                    &mut apps,
                )
            }
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        let pins = std::array::from_fn(|i| apps.len() + i);
        for _ in 0..8 {
            apps.push(App::named("Assign", ""))
        }
        let mut lib = Self {
            apps,
            pins,
            history: true,
        };
        // Reconcile stored launch paths with the refreshed catalog.
        if let Ok(data) = fs::read_to_string(file) {
            for row in data.lines() {
                if row == "paused" {
                    lib.history = false;
                    continue;
                }
                let Some((path, meta)) = row.split_once('\t') else {
                    continue;
                };
                let Some(idx) = lib.ensure(path) else {
                    continue;
                };
                let mut fields = meta.split_whitespace();
                if let Some(slot) = fields
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&n| n < 8)
                {
                    lib.pins[slot] = idx
                }
                let a = &mut lib.apps[idx];
                a.last = fields
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0)
                    .min(now);
                for (n, v) in a.days.iter_mut().zip(fields) {
                    *n = v.parse().unwrap_or(0)
                }
                a.age(now);
            }
        }
        lib
    }
    pub fn save(&self, file: &Path) -> io::Result<()> {
        use std::fmt::Write;
        let mut s = String::new();
        if !self.history {
            s.push_str("paused\n")
        }
        for (i, a) in self.apps.iter().enumerate() {
            let slot = self.pins.iter().position(|&p| p == i).unwrap_or(8);
            if a.path.is_empty() || (slot == 8 && a.last == 0) {
                continue;
            }
            write!(s, "{}\t{} {}", a.path, slot, a.last).unwrap();
            if a.last > 0 {
                for n in a.days {
                    write!(s, " {n}").unwrap()
                }
            }
            s.push('\n');
        }
        fs::create_dir_all(file.parent().unwrap())?;
        let temp = file.with_extension("tmp");
        fs::write(&temp, s)?;
        fs::rename(temp, file)
    }
    pub fn pin(&mut self, i: usize, slot: usize) {
        if let Some(old) = self.pins.iter().position(|&p| p == i) {
            self.pins.swap(old, slot)
        } else {
            self.pins[slot] = i
        }
    }
    pub fn page(&self, tab: usize, query: &str) -> Vec<usize> {
        if !query.is_empty() {
            let q = query.to_lowercase();
            let mut hits: Vec<_> = (0..self.apps.len())
                .filter(|&i| {
                    !self.apps[i].path.is_empty() && self.apps[i].name.to_lowercase().contains(&q)
                })
                .collect();
            hits.sort_by_key(|&i| !self.apps[i].name.to_lowercase().starts_with(&q));
            return hits;
        }
        if tab == 0 {
            return self.pins.to_vec();
        }
        let mut ids: Vec<_> = (0..self.apps.len())
            .filter(|&i| self.apps[i].last > 0)
            .collect();
        ids.sort_by_key(|&i| std::cmp::Reverse(self.apps[i].last));
        if tab == 2 {
            ids.sort_by(|&a, &b| self.apps[b].score().total_cmp(&self.apps[a].score()))
        }
        ids
    }
}

#[cfg(test)]
pub fn sector(x: f32, y: f32, old: Option<usize>) -> Option<usize> {
    direction(x, y, old, 8)
}
pub fn direction(x: f32, y: f32, old: Option<usize>, slots: usize) -> Option<usize> {
    let r = x.hypot(y);
    if !r.is_finite() || r < 22. || (r < 32. && old.is_none()) {
        return None;
    }
    let step = 360. / slots as f32;
    let a = x.atan2(-y).to_degrees().rem_euclid(360.);
    if let Some(i) = old {
        if ((a - i as f32 * step + 180.).rem_euclid(360.) - 180.).abs() < step / 2. + 4. {
            return old;
        }
    }
    Some((((a + step / 2.) / step) as usize) % slots)
}
pub fn placement(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, bool) {
    let cx = x.clamp(HALF, w - HALF);
    let cy = y.clamp(HALF, h - HALF);
    (cx, cy, (x - cx).hypot(y - cy) < 22.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_and_directions() {
        let file = std::env::temp_dir().join(format!("wheel-layout-{}.tsv", std::process::id()));
        let mut lib = Library::load(&file.with_extension("state"), 0);
        for n in 4..=12 {
            let data=format!("wheel1\t{n}\t110\t0099EE\t85\t36\t0\t12\t150\t75\t3\ngroup\tMy tools\tms-settings:sound\tms-settings:display\n{}", "empty\t\t\n".repeat(11));
            fs::write(&file, data).unwrap();
            let layout = Layout::read(&file, &mut lib);
            assert_eq!(layout.slots.len(), n);
            assert_eq!(layout.slots[0].targets.len(), 2);
            assert_eq!(layout.slots[0].title, "My tools");
            assert_eq!((layout.key, layout.cap, layout.motion), (75, 3, false));
            for i in 0..n {
                let a = std::f32::consts::TAU * i as f32 / n as f32;
                assert_eq!(direction(130. * a.sin(), -130. * a.cos(), None, n), Some(i));
            }
        }
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn wheel() {
        for i in 0..8 {
            let a = (i as f32 * 45.).to_radians();
            assert_eq!(sector(60. * a.sin(), -60. * a.cos(), None), Some(i))
        }
        assert_eq!(sector(0., 0., Some(3)), None);
        assert_eq!(sector(28., 0., None), None);
        assert_eq!(sector(28., 0., Some(2)), Some(2));
        assert_eq!(sector(45., -100., Some(0)), Some(0));
        assert_eq!(sector(45., -100., None), Some(1));
        assert!(!placement(5., 5., 1280., 800.).2);
        assert!(placement(500., 400., 1280., 800.).2);
    }
    #[test]
    fn history() {
        let dir = std::env::temp_dir().join(format!("wheel-test-{}", std::process::id()));
        let file = dir.join("usage.txt");
        let now = 10_000_000;
        let mut lib = Library::load(&file, now);
        lib.pin(0, 0);
        lib.pin(1, 1);
        lib.pin(1, 0);
        lib.apps[1].record(now - 7 * 86400);
        lib.apps[1].record(now - 7 * 86400 + 1);
        lib.apps[0].record(now);
        lib.save(&file).unwrap();
        let l = Library::load(&file, now);
        assert_eq!(l.pins[..2], [1, 0]);
        assert_eq!(l.apps[1].score(), 0.5);
        assert_eq!(l.page(2, ""), vec![0, 1]);
        assert!(Library::load(&file, now + 28 * 86400)
            .page(1, "")
            .is_empty());
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap()
    }
}
