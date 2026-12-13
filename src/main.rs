#![windows_subsystem = "windows"]
mod draw;
mod model;
use model::*;
use std::{
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::*,
            Gdi::*,
            GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput},
        },
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
unsafe fn warn(text: &str) {
    MessageBoxW(
        null_mut(),
        wide(text).as_ptr(),
        w!("Arcis"),
        MB_OK | MB_ICONWARNING,
    );
}
unsafe fn cursor() -> POINT {
    let mut p = zeroed();
    GetCursorPos(&mut p);
    p
}
#[derive(Clone)]
struct Entry {
    name: String,
    glyph: String,
    window: Option<(HWND, u32)>,
    app: Option<usize>,
}
unsafe fn pid(h: HWND) -> u32 {
    let mut id = 0;
    GetWindowThreadProcessId(h, &mut id);
    id
}
unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> i32 {
    if IsWindowVisible(h) == 0 || GetShellWindow() == h || pid(h) == std::process::id() {
        return 1;
    }
    let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if style & WS_EX_TOOLWINDOW != 0
        || (!GetWindow(h, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0)
    {
        return 1;
    }
    let mut hidden = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&mut hidden as *mut u32).cast(), 4);
    if hidden != 0 {
        return 1;
    }
    let mut buf = [0u16; 512];
    let len = GetWindowTextW(h, buf.as_mut_ptr(), 512) as usize;
    if len != 0 {
        let entries = &mut *(l as *mut Vec<Entry>);
        entries.push(Entry {
            name: String::from_utf16_lossy(&buf[..len]),
            glyph: "\u{e737}".into(),
            window: Some((h, pid(h))),
            app: None,
        });
    }
    1
}
struct Fan {
    limit: usize,
    slot: usize,
    items: Vec<Entry>,
    page: usize,
    child: Option<usize>,
    started: std::time::Instant,
}
impl Fan {
    fn visible(&self) -> &[Entry] {
        let from = self.page * self.limit;
        &self.items[from..(from + self.limit).min(self.items.len())]
    }
    fn cycle(&mut self, back: bool) {
        let pages = self.items.len().div_ceil(self.limit).max(1);
        self.page = (self.page + if back { pages - 1 } else { 1 }) % pages;
        self.child = None;
    }
}
struct State {
    layout: Layout,
    fan: Option<Fan>,
    icons: std::collections::HashMap<(bool, usize), Option<draw::Icon>>,
    lib: Library,
    file: PathBuf,
    items: Vec<Entry>,
    tab: usize,
    offset: usize,
    search: String,
    selected: Option<usize>,
    controls: bool,
    pos: POINT,
    origin: POINT,
    last_mouse: POINT,
    moved: bool,
    started: std::time::Instant,

    motion: draw::Motion,
    clear: bool,
    scale: f32,
    hold: bool,
    blocked: bool,
    scroll: i32,
    visible: bool,
    pending_settings: Option<std::time::Instant>,
}
impl State {
    fn new() -> Self {
        #[cfg(not(test))]
        let file = {
            let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
            let dir = base.join("Arcis");
            let legacy = base.join("Wheel");
            if !dir.exists() && legacy.exists() {
                let _ = std::fs::create_dir_all(&dir);
                for f in ["layout.tsv", "state.tsv", "catalog.tsv"] {
                    let src = legacy.join(f);
                    let dst = dir.join(f);
                    if src.exists() && !dst.exists() {
                        let _ = std::fs::copy(src, dst);
                    }
                }
            }
            dir.join("state.tsv")
        };
        #[cfg(test)]
        let file = std::env::temp_dir()
            .join(format!("arcis-isolated-{}", std::process::id()))
            .join("state.tsv");
        let mut lib = Library::load(&file, now());
        let layout = Layout::read(&file.with_file_name("layout.tsv"), &mut lib);
        Self {
            fan: None,
            icons: Default::default(),
            lib,
            layout,
            file,
            items: vec![],
            tab: 0,
            offset: 0,
            search: String::new(),
            selected: None,
            controls: false,
            pos: POINT { x: 0, y: 0 },
            origin: POINT { x: 0, y: 0 },
            last_mouse: POINT { x: 0, y: 0 },
            moved: false,
            started: std::time::Instant::now(),

            motion: draw::Motion::default(),
            clear: true,
            scale: 1.,
            hold: false,
            blocked: false,
            scroll: 0,
            visible: false,
            pending_settings: None,
        }
    }
    fn save(&self) {
        if let Err(e) = self.lib.save(&self.file) {
            unsafe { warn(&format!("Could not save Arcis preferences.\n{e}")) }
        }
    }
    unsafe fn refresh(&mut self) {
        self.selected = None;
        self.motion.weights.fill(0.);
        self.controls = false;
        self.offset = 0;
        self.icons.retain(|(window, id), _| {
            !window
                && (self.lib.pins.contains(id)
                    || self.layout.slots.iter().any(|s| s.targets.contains(id)))
        });
        self.fan = None;
        self.items = self.entries(self.tab, &self.search);
        if !self.search.is_empty() && !self.items.is_empty() {
            self.selected = Some(0)
        }
    }
    unsafe fn entries(&self, tab: usize, search: &str) -> Vec<Entry> {
        if tab == 3 && search.is_empty() {
            let mut windows = Vec::new();
            EnumWindows(Some(collect), (&mut windows as *mut Vec<Entry>) as isize);
            return windows;
        }
        if tab == HOME && search.is_empty() {
            return self
                .layout
                .slots
                .iter()
                .map(|s| {
                    let app = if s.kind == "app" {
                        s.targets.first().copied()
                    } else {
                        None
                    };
                    let name = if !s.title.is_empty() {
                        s.title.clone()
                    } else if let Some(i) = app {
                        self.lib.apps[i].name.clone()
                    } else {
                        match s.kind.as_str() {
                            "group" => "Custom group",
                            "recent" => "Recent",
                            "open" => "Open windows",
                            "settings" => "Settings",
                            "frequent" => "Most used",
                            "pins" => "Pinned",
                            _ => "Assign",
                        }
                        .into()
                    };
                    Entry {
                        name,
                        glyph: s.glyph().into(),
                        app,
                        window: None,
                    }
                })
                .collect();
        }
        self.lib
            .page(if tab == HOME { 0 } else { tab }, search)
            .into_iter()
            .map(|i| self.entry(i))
            .collect()
    }
    fn entry(&self, i: usize) -> Entry {
        let a = &self.lib.apps[i];
        Entry {
            name: a.name.clone(),
            glyph: a.glyph.clone(),
            app: Some(i),
            window: None,
        }
    }
    fn home(&self) -> bool {
        self.tab == HOME && !self.controls && self.search.is_empty()
    }
    fn slots(&self) -> usize {
        if self.home() {
            self.layout.slots.len()
        } else {
            8
        }
    }
    fn parent(&self, i: usize) -> bool {
        self.home() && self.layout.slots.get(i).is_some_and(|s| s.branch())
    }
    unsafe fn sync_fan(&mut self) {
        let slot = self.selected.filter(|&i| self.parent(i));
        if slot == self.fan.as_ref().map(|f| f.slot) {
            return;
        }
        self.motion.children.fill(0.);
        self.fan = slot.map(|slot| {
            let spec = &self.layout.slots[slot];
            let items = match spec.kind.as_str() {
                "settings" => TOOLS
                    .iter()
                    .map(|&(glyph, name, _)| Entry {
                        name: name.into(),
                        glyph: glyph.into(),
                        app: None,
                        window: None,
                    })
                    .collect(),
                "open" => self.entries(3, ""),
                "recent" => self.entries(1, ""),
                "pins" => self.entries(0, ""),
                "group" => spec.targets.iter().map(|&i| self.entry(i)).collect(),
                _ => self.entries(2, ""),
            };
            Fan {
                limit: self.layout.cap,
                slot,
                items,
                child: None,
                page: 0,
                started: std::time::Instant::now(),
            }
        });
    }
    fn selection(&self) -> (Option<usize>, Option<usize>) {
        (self.selected, self.fan.as_ref().and_then(|f| f.child))
    }
    unsafe fn open(&mut self, h: HWND, held: bool) {
        KillTimer(h, 3);
        self.pending_settings = None;
        self.origin = cursor();
        self.last_mouse = self.origin;
        self.moved = false;
        self.started = std::time::Instant::now();
        self.motion = draw::Motion::start();
        self.motion.configure(self.layout.motion, self.layout.speed);

        let monitor = MonitorFromPoint(self.origin, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let r = info.rcWork;
        let mut dx = 96;
        let mut dy = 96;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let w = (r.right - r.left) as f32;
        let height = (r.bottom - r.top) as f32;
        let s = (dx as f32 / 96. * self.layout.scale).min(w.min(height) / (2. * HALF + 1.));
        if s <= 0. {
            return;
        }
        self.scale = s;
        let (x, y, center) = placement(
            (self.origin.x - r.left) as f32 / s,
            (self.origin.y - r.top) as f32 / s,
            w / s,
            height / s,
        );
        self.pos = POINT {
            x: r.left + ((x - HALF) * s).round() as i32,
            y: r.top + ((y - HALF) * s).round() as i32,
        };
        self.hold = held && center;
        self.scroll = 0;
        self.blocked = false;
        self.tab = HOME;
        self.search.clear();
        self.refresh();
        if !self.render(h) {
            warn("Could not draw the wheel.");
            return;
        }
        self.visible = true;
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);

        if self.hold && (GetForegroundWindow() != h || SetTimer(h, 1, 16, None) == 0) {
            self.hold = false;
            self.render(h);
        }
    }
    unsafe fn hide(&mut self, h: HWND) {
        self.hold = false;
        self.visible = false;
        self.fan = None;
        self.pending_settings = None;
        KillTimer(h, 3);
        KillTimer(h, 2);
        KillTimer(h, 1);
        ShowWindow(h, SW_HIDE);
        self.items.clear();
        self.icons.retain(|(window, _), _| !window);
        self.search.clear();
    }
    fn point(&self, p: POINT) -> (f32, f32) {
        (
            (p.x - self.pos.x) as f32 / self.scale - HALF,
            (p.y - self.pos.y) as f32 / self.scale - HALF,
        )
    }
    fn count(&self) -> usize {
        if self.controls {
            8
        } else {
            self.items
                .len()
                .saturating_sub(self.offset)
                .min(self.slots())
        }
    }
    fn hover(&mut self, p: POINT) {
        let slots = self.slots();
        let (x, y) = self.point(p);
        let r = x.hypot(y);
        if let Some(f) = &mut self.fan {
            f.child = None;
            let axis = (f.slot as f32 * (360. / slots as f32) - 90.).to_radians();
            let forward = x * axis.cos() + y * axis.sin();
            if r <= HALF && (r > OUTER + LIFT || forward > 160.) {
                f.child = fan_hit(f.slot, x, y, f.visible().len(), slots);
                if f.child.is_some() || forward > r * 0.75 {
                    return;
                }
            }
        }
        if r < 22. {
            self.blocked = false
        }
        let travel =
            ((p.x - self.origin.x) as f32).hypot((p.y - self.origin.y) as f32) / self.scale;
        self.moved |= travel >= 8.;
        self.selected = if self.hold {
            if self.blocked || (self.selected.is_none() && travel < 32.) {
                None
            } else {
                direction(x, y, self.selected, slots)
            }
        } else {
            ring(x, y, slots)
        }
        .filter(|&i| i < self.count());
    }
    unsafe fn execute(&mut self, h: HWND, index: usize) {
        if self.controls {
            if index < TABS.len() {
                self.tab = if self.tab == index { HOME } else { index };
                self.search.clear();
                self.refresh();
                self.render(h);
            } else if let Some(tool) = TOOLS.get(index - TABS.len()) {
                self.launch_item(h, tool.2);
            }
            return;
        }
        if self.parent(index) {
            self.selected = Some(index);
            self.sync_fan();
            let f = self.fan.as_ref().unwrap();
            if let Some(i) = f.child {
                if self.layout.slots[index].kind == "settings" {
                    let target = TOOLS[f.page * f.limit + i].2;
                    self.launch_item(h, target);
                } else if let Some(e) = f.visible().get(i).cloned() {
                    self.dispatch(h, e)
                }
            } else {
                self.render(h);
            }
            return;
        }
        let Some(e) = self.items.get(self.offset + index).cloned() else {
            return;
        };
        if self.home() && e.app.is_none() {
            self.hide(h);
            studio(Some(index));
            return;
        }
        self.dispatch(h, e)
    }
    unsafe fn dispatch(&mut self, h: HWND, e: Entry) {
        if let Some((target, id)) = e.window {
            if IsWindow(target) == 0 || pid(target) != id || IsWindowVisible(target) == 0 {
                self.hide(h);
                warn("That window closed.");
                return;
            }
            if IsIconic(target) != 0 {
                ShowWindowAsync(target, SW_RESTORE);
            }
            SetForegroundWindow(target);
            self.hide(h);
            let fg = GetForegroundWindow();
            if fg != target && GetAncestor(fg, GA_ROOTOWNER) != target {
                FlashWindow(target, 1);
            }
        } else if let Some(i) = e.app {
            let path = self.lib.apps[i].path.clone();
            if path.is_empty() {
                self.hide(h);
                studio(None);
                return;
            }
            if self.launch_item(h, &path) && self.lib.history {
                self.lib.apps[i].record(now());
                self.save()
            }
        }
    }
    unsafe fn launch_item(&mut self, h: HWND, path: &str) -> bool {
        AllowSetForegroundWindow(ASFW_ANY);
        let ok = ShellExecuteW(
            null_mut(),
            w!("open"),
            wide(path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32;
        if !ok {
            self.hide(h);
            warn("Windows could not open this item. Check that the app is installed.");
            return false;
        }
        if path.starts_with("ms-settings:") {
            if focus_settings() {
                self.hide(h);
                return true;
            }
            KillTimer(h, 1);
            KillTimer(h, 2);
            self.hold = false;
            self.fan = None;
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 0,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                h,
                null_mut(),
                null(),
                null(),
                null_mut(),
                null(),
                0,
                &blend,
                ULW_ALPHA,
            );
            self.pending_settings = Some(std::time::Instant::now());
            if SetTimer(h, 3, 40, None) == 0 {
                self.hide(h);
            }
        } else {
            self.hide(h);
        }
        true
    }
    unsafe fn click(&mut self, h: HWND, p: POINT) {
        let slots = self.slots();
        let (x, y) = self.point(p);
        self.hold = false;
        KillTimer(h, 1);
        if let Some(f) = &mut self.fan {
            if ring(x, y, slots) == Some(f.slot) && f.items.len() > f.limit {
                f.cycle(false);
                self.render(h);
                return;
            }
            f.child = fan_hit(f.slot, x, y, f.visible().len(), slots);
            if f.child.is_some() {
                let index = f.slot;
                self.execute(h, index);
                return;
            }
        }
        if x.hypot(y) < INNER {
            self.toggle_controls(h);
        } else if let Some(i) = ring(x, y, slots).filter(|&i| i < self.count()) {
            self.execute(h, i)
        } else {
            self.hide(h)
        }
    }
    unsafe fn toggle_controls(&mut self, h: HWND) {
        self.controls = !self.controls;
        self.selected = None;
        self.motion.weights.fill(0.);
        self.render(h);
    }
    unsafe fn key(&mut self, h: HWND, k: u16) {
        if k == VK_ESCAPE && self.controls {
            self.toggle_controls(h);
            return;
        }
        if k == VK_ESCAPE && self.tab != HOME && self.search.is_empty() {
            self.tab = HOME;
            self.refresh();
            self.render(h);
            return;
        }
        if k == VK_ESCAPE && self.search.is_empty() {
            self.hide(h);
            return;
        }
        self.hold = false;
        KillTimer(h, 1);
        if let Some(f) = &mut self.fan {
            match k {
                VK_UP | VK_DOWN if !f.visible().is_empty() => {
                    let n = f.visible().len();
                    f.child = Some(
                        f.child
                            .map_or(0, |i| (i + if k == VK_UP { n - 1 } else { 1 }) % n),
                    );
                    self.render(h);
                    return;
                }
                VK_NEXT | VK_PRIOR => {
                    f.cycle(k == VK_PRIOR);
                    self.render(h);
                    return;
                }
                _ => {}
            }
        }
        let n = self.count();
        match k {
            VK_LEFT | VK_RIGHT if n != 0 => {
                self.selected = Some(
                    self.selected
                        .map_or(0, |i| (i + if k == VK_LEFT { n - 1 } else { 1 }) % n),
                )
            }
            VK_TAB => {
                self.toggle_controls(h);
                return;
            }
            VK_UP | VK_DOWN => {
                self.tab = (self.tab + if k == VK_UP { 4 } else { 1 }) % 5;
                self.search.clear();
                self.refresh()
            }
            VK_NEXT | VK_PRIOR if !self.home() && !self.controls && self.items.len() > 8 => {
                let pages = self.items.len().div_ceil(8);
                self.offset =
                    8 * ((self.offset / 8 + if k == VK_NEXT { 1 } else { pages - 1 }) % pages);

                self.selected = Some(0);
            }
            VK_RETURN => {
                if let Some(i) = self.selected {
                    self.execute(h, i)
                } else {
                    self.toggle_controls(h);
                }
                return;
            }
            VK_ESCAPE | VK_BACK => {
                if k == VK_BACK {
                    self.search.pop();
                } else {
                    self.search.clear()
                }
                self.refresh()
            }
            VK_F4 => {
                let target = self.selected.filter(|_| self.home());
                self.hide(h);
                studio(target);
                return;
            }
            VK_F2 => {
                self.menu(h, self.selected);
                return;
            }
            _ => {}
        }
        self.render(h);
    }
    unsafe fn menu(&mut self, h: HWND, slot: Option<usize>) {
        let item = slot
            .filter(|_| !self.controls)
            .and_then(|i| self.items.get(self.offset + i)?.app);
        self.hold = false;
        KillTimer(h, 1);
        let m = CreatePopupMenu();
        if m.is_null() {
            return;
        }
        AppendMenuW(m, MF_STRING, 15, w!("Customize Arcis…"));
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        if item.is_some() {
            for (i, &a) in self.lib.pins.iter().enumerate() {
                let t = format!(
                    "Pin to {}   ·   {}",
                    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][i],
                    self.lib.apps[a].name
                );
                AppendMenuW(m, MF_STRING, i + 1, wide(&t).as_ptr());
            }
            AppendMenuW(m, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(
            m,
            MF_STRING,
            10,
            if self.lib.history {
                w!("Pause history")
            } else {
                w!("Resume history")
            },
        );
        AppendMenuW(
            m,
            MF_STRING | if self.clear { MF_CHECKED } else { 0 },
            14,
            w!("Translucent segments"),
        );
        AppendMenuW(m, MF_STRING, 11, w!("Clear history…"));
        AppendMenuW(m, MF_STRING, 12, w!("How to use Arcis"));
        AppendMenuW(m, MF_STRING, 13, w!("Quit Arcis"));
        let p = cursor();
        SetForegroundWindow(h);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        DestroyMenu(m);
        match cmd {
            1..=8 => {
                if let Some(i) = item {
                    self.lib.pin(i, cmd as usize - 1);
                    self.save();
                    self.search.clear();
                    self.tab = 0;
                    self.refresh()
                }
            }
            10 => {
                self.lib.history = !self.lib.history;
                self.save()
            }
            11 => {
                if MessageBoxW(
                    h,
                    w!("Clear recent and most used history? Pins will stay."),
                    w!("Arcis"),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    for a in &mut self.lib.apps {
                        a.last = 0;
                        a.days.fill(0)
                    }
                    self.save();
                    self.refresh();
                }
            }
            12 => {
                MessageBoxW(h,w!("Use your configured shortcut to open Arcis. Hold its last key and point, then release to select. Near edges use a click.\n\nType an app name to search Start shortcuts. Right-click a result to pin it.\n\nArrow keys select and change pages. Click the center or press Tab for pages and quick settings. Hover a dotted segment to reveal shortcuts. Click the parent segment or scroll to see more. Page Up / Down shows more. Enter opens, F2 pins, Esc cancels.\n\nRecent and Most used count launches from Arcis. Right-click the tray icon to quit."),w!("Arcis"),MB_OK);
            }
            13 => PostQuitMessage(0),
            15 => {
                let target = slot.filter(|_| self.home());
                self.hide(h);
                studio(target)
            }
            14 => self.clear = !self.clear,
            _ => {}
        }
        if self.visible {
            self.render(h);
        }
    }
}
fn ring(x: f32, y: f32, slots: usize) -> Option<usize> {
    if (INNER..=OUTER + LIFT).contains(&x.hypot(y)) {
        direction(x, y, None, slots)
    } else {
        None
    }
}
unsafe fn focus_settings() -> bool {
    let sw = FindWindowW(w!("ApplicationFrameWindow"), w!("Settings"));
    if sw.is_null() || IsWindowVisible(sw) == 0 {
        return false;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        sw,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return false;
    }
    if IsIconic(sw) != 0 {
        ShowWindow(sw, SW_RESTORE);
    }
    SetForegroundWindow(sw);
    BringWindowToTop(sw);
    let fg = GetForegroundWindow();
    fg == sw || GetAncestor(fg, GA_ROOTOWNER) == sw
}

const TRAY: u32 = WM_APP + 1;
const BLUR: u32 = WM_APP + 2;
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ACTIVATEAPP if w == 0 => {
            PostMessageW(h, BLUR, 0, 0);
            0
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        TRAY => {
            PostMessageW(h, TRAY + 10, w, l);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    if !FindWindowW(w!("ArcisLauncher"), w!("Arcis")).is_null() {
        return;
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: GetModuleHandleW(null()),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: w!("ArcisLauncher"),
        ..zeroed()
    };
    if RegisterClassW(&class) == 0 {
        return warn("Could not register the Arcis window.");
    }
    let h = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        class.lpszClassName,
        w!("Arcis"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        class.hInstance,
        null(),
    );
    if h.is_null() {
        return warn("Could not create Arcis.");
    }
    let mut state = State::new();
    if RegisterHotKey(
        h,
        1,
        MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
        state.layout.key,
    ) == 0
    {
        warn(
            "This shortcut is busy. Use the tray menu to choose another shortcut in Arcis Studio.",
        );
    }
    let icon = draw::tray_icon();
    let mut tray = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        hIcon: if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        },
        ..zeroed()
    };
    let tip = wide("Arcis  •  Right-click to customize");
    tray.szTip[..tip.len()].copy_from_slice(&tip);
    if Shell_NotifyIconW(NIM_ADD, &tray) == 0 {
        warn("Arcis could not add its tray control.");
        DestroyWindow(h);
        return;
    }
    let restart = RegisterWindowMessageW(w!("TaskbarCreated"));

    state.open(h, false);
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let k = msg.wParam as u16;
        if msg.hwnd == h {
            match msg.message {
                m if m == restart && m != 0 => {
                    Shell_NotifyIconW(NIM_ADD, &tray);
                    continue;
                }
                m if m == TRAY + 10 => {
                    match msg.lParam as u32 {
                        WM_LBUTTONUP => state.open(h, false),
                        WM_RBUTTONUP => state.menu(h, None),
                        _ => {}
                    }
                    continue;
                }
                m if m == WM_APP + 40 => {
                    let mut next = State::new();
                    if next.layout.key != state.layout.key {
                        UnregisterHotKey(h, 1);
                        if RegisterHotKey(
                            h,
                            1,
                            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                            next.layout.key,
                        ) == 0
                        {
                            next.layout.key = state.layout.key;
                            RegisterHotKey(
                                h,
                                1,
                                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                                next.layout.key,
                            );
                            warn("Shortcut unavailable. The previous shortcut is still selected for this session.");
                        }
                    }
                    state.hide(h);
                    state = next;
                    continue;
                }
                WM_HOTKEY => {
                    if state.visible
                        && state.pending_settings.is_none()
                        && GetForegroundWindow() == h
                    {
                        state.hide(h)
                    } else {
                        state.open(h, GetAsyncKeyState(state.layout.key as i32) < 0)
                    }
                    continue;
                }
                BLUR if state.visible && GetForegroundWindow() != h => {
                    state.hide(h);
                    continue;
                }
                _ => {}
            }
            if state.visible {
                if let Some(started) = state.pending_settings {
                    match msg.message {
                        WM_TIMER if msg.wParam == 3 => {
                            if focus_settings()
                                || started.elapsed().as_millis() >= 1500
                                || GetForegroundWindow() != h
                            {
                                state.hide(h);
                            }
                            continue;
                        }
                        WM_TIMER | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN
                        | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR => {
                            continue;
                        }
                        _ => {}
                    }
                }
                match msg.message {
                    WM_TIMER if msg.wParam == 2 => {
                        state.render(h);
                        continue;
                    }
                    WM_TIMER if state.hold && msg.wParam == 1 => {
                        if state.started.elapsed().as_secs() > 10 {
                            state.hide(h);
                            continue;
                        }
                        let p = cursor();
                        let before = state.selection();
                        state.hover(p);
                        if GetAsyncKeyState(state.layout.key as i32) >= 0 {
                            KillTimer(h, 1);
                            state.hold = false;
                            if GetForegroundWindow() != h {
                                state.hide(h)
                            } else if let Some(i) = state.selected {
                                state.execute(h, i)
                            } else if state.blocked
                                || (!state.moved && state.started.elapsed().as_millis() < 180)
                            {
                                state.render(h);
                            } else {
                                state.hide(h)
                            }
                        } else if before != state.selection() {
                            state.render(h);
                        }
                        continue;
                    }
                    WM_MOUSEMOVE => {
                        if msg.pt.x == state.last_mouse.x && msg.pt.y == state.last_mouse.y {
                            continue;
                        }
                        state.last_mouse = msg.pt;
                        let before = state.selection();
                        state.hover(msg.pt);
                        if before != state.selection() {
                            state.render(h);
                        }
                        continue;
                    }
                    WM_LBUTTONDOWN => {
                        state.click(h, msg.pt);
                        continue;
                    }
                    WM_RBUTTONDOWN => {
                        let (x, y) = state.point(msg.pt);
                        state.menu(h, ring(x, y, state.slots()));
                        continue;
                    }
                    WM_MOUSEWHEEL => {
                        state.scroll += ((msg.wParam >> 16) as i16) as i32;
                        if state.scroll.abs() >= 120 {
                            if let Some(f) = &mut state.fan {
                                f.cycle(state.scroll > 0);
                                state.scroll %= 120;
                                state.render(h);
                                continue;
                            }
                            state.tab = (state.tab + if state.scroll > 0 { 4 } else { 1 }) % 5;
                            state.scroll %= 120;
                            state.blocked = true;
                            state.search.clear();
                            state.refresh();
                            state.render(h);
                        }
                        continue;
                    }
                    WM_KEYDOWN if k as u32 == state.layout.key && state.hold => continue,
                    WM_KEYDOWN => {
                        TranslateMessage(&msg);
                        state.key(h, k);
                        continue;
                    }
                    WM_CHAR => {
                        if let Some(c) =
                            char::from_u32(msg.wParam as u32).filter(|c| !c.is_control())
                        {
                            if state.search.len() < 80
                                && (!c.is_whitespace() || !state.search.is_empty())
                            {
                                state.search.push(c);
                                state.refresh();
                                state.render(h);
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Shell_NotifyIconW(NIM_DELETE, &tray);
    if !icon.is_null() {
        DestroyIcon(icon);
    }
    UnregisterHotKey(h, 1);
    DestroyWindow(h);
}
fn studio(slot: Option<usize>) {
    let result = std::env::current_exe().and_then(|p| {
        std::process::Command::new(p.with_file_name("Arcis Studio.exe"))
            .arg(slot.unwrap_or(0).to_string())
            .spawn()
    });
    if result.is_err() {
        unsafe { warn("Place Arcis Studio.exe next to Arcis.exe.") }
    }
}
fn main() {
    unsafe {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..zeroed()
        };
        if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
            return warn("Cannot initialize Windows graphics.");
        }
        CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32);
        run();
        CoUninitialize();
        GdiplusShutdown(token);
    }
}
#[test]
fn hover_across_gap_to_each_child() {
    let mut s = State::new();
    s.tab = HOME;
    unsafe {
        s.refresh();
    }
    let at = |x: f32, y: f32| POINT {
        x: (HALF + x).round() as i32,
        y: (HALF + y).round() as i32,
    };
    for i in 0..CAP {
        s.hover(at(139., 0.));
        unsafe {
            s.sync_fan();
        }
        assert_eq!(s.selection(), (Some(2), None));
        let (x, y) = fan_xy(2, i, CAP, 1., &[0.; CAP], 8);
        for step in 1..=20 {
            let t = step as f32 / 20.;
            s.hover(at(139. + t * (x - 139.), t * y));
            assert_eq!(s.selected, Some(2));
        }
        assert_eq!(s.selection(), (Some(2), Some(i)));
        s.hover(at(0., 0.));
        unsafe {
            s.sync_fan();
        }
        assert!(s.fan.is_none());
    }
    for parent in [5, 6, 7] {
        for i in 0..CAP {
            let (x, y) = fan_xy(parent, i, CAP, 1., &[0.; CAP], 8);
            assert!(x < 0. && x.hypot(y) + 38. < HALF);
            assert_eq!(fan_hit(parent, x, y, CAP, 8), Some(i));
        }
    }
}
#[test]
fn open_pages_reach_all_windows() {
    let mut f = Fan {
        limit: CAP,
        slot: 6,
        items: (0..8)
            .map(|i| Entry {
                name: i.to_string(),
                window: None,
                app: None,
                glyph: String::new(),
            })
            .collect(),
        page: 0,
        child: Some(1),
        started: std::time::Instant::now(),
    };
    assert_eq!(f.visible().len(), 6);
    f.cycle(false);
    assert_eq!(f.child, None);
    assert_eq!(f.visible()[1].name, "7");
    f.cycle(false);
    assert_eq!(f.page, 0);
    f.cycle(true);
    assert_eq!(f.page, 1);
}
