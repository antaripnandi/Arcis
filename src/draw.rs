use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
const WHITE: u32 = 0xfff6f7fa;

const DARK: u32 = 0xff101214;
const PANEL: u32 = 0xe322202b;

#[derive(Default)]
pub struct Motion {
    enabled: bool,
    last: Option<std::time::Instant>,
    pub weights: [f32; MAX],
    pub children: [f32; CAP],
    ticking: bool,
    speed: f32,
}
impl Motion {
    pub fn configure(&mut self, on: bool, speed: f32) {
        self.enabled &= on;
        self.speed = speed
    }
    pub unsafe fn start() -> Self {
        let mut animate = 0i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animate as *mut i32).cast(),
            0,
        );
        Self {
            enabled: animate != 0,
            ..Self::default()
        }
    }
    fn advance(
        &mut self,
        selected: Option<usize>,
        child: Option<usize>,
        elapsed: f32,
    ) -> (f32, bool) {
        let now = std::time::Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |t| now.duration_since(t).as_secs_f32());
        let reveal = if self.enabled {
            1. - (1. - (elapsed * self.speed.max(0.5) / 0.16).min(1.)).powi(3)
        } else {
            1.
        };
        let mut moving = reveal < 1.;
        for (v, on) in self
            .weights
            .iter_mut()
            .enumerate()
            .map(|(i, v)| (v, Some(i) == selected))
            .chain(
                self.children
                    .iter_mut()
                    .enumerate()
                    .map(|(i, v)| (v, Some(i) == child)),
            )
        {
            let target = if on { 1. } else { 0. };
            if self.enabled {
                // Retarget from the displayed frame even during a fast sweep.
                *v = target + (*v - target) * (-dt.min(0.022) * self.speed.max(0.5) / 0.035).exp();
                if (*v - target).abs() < 0.015 {
                    *v = target
                }
            } else {
                *v = target
            }
            moving |= *v != target;
        }
        (reveal, moving)
    }
}

pub struct Icon(*mut GpBitmap, #[allow(dead_code)] Vec<u32>);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.0.cast());
        }
    }
}

impl Icon {
    unsafe fn copy(h: HICON) -> Option<Self> {
        if h.is_null() {
            return None;
        }
        let mut bitmap = null_mut();
        // Preserve 32-bit alpha. GDI+'s HICON conversion can turn the corners black.
        let mut icon: ICONINFO = zeroed();
        if GetIconInfo(h, &mut icon) == 0 {
            return None;
        }
        let mut data: BITMAP = zeroed();
        GetObjectW(
            icon.hbmColor,
            size_of::<BITMAP>() as i32,
            (&mut data as *mut BITMAP).cast(),
        );
        let (w, hgt) = (data.bmWidth, data.bmHeight);
        let mut pixels = Vec::<u32>::new();
        if data.bmBitsPixel == 32 && (1..=512).contains(&w) && (1..=512).contains(&hgt) {
            pixels.resize((w * hgt) as usize, 0);
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -hgt,
                biPlanes: 1,
                biBitCount: 32,
                ..zeroed()
            };
            let dc = CreateCompatibleDC(null_mut());
            GetDIBits(
                dc,
                icon.hbmColor,
                0,
                hgt as u32,
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            DeleteDC(dc);
        }
        DeleteObject(icon.hbmColor);
        DeleteObject(icon.hbmMask);
        if pixels.iter().any(|p| p >> 24 != 0)
            && GdipCreateBitmapFromScan0(
                w,
                hgt,
                w * 4,
                0xE200B,
                pixels.as_ptr().cast(),
                &mut bitmap,
            ) == 0
        {
            return Some(Self(bitmap, pixels));
        }
        (GdipCreateBitmapFromHICON(h, &mut bitmap) == 0).then(|| Self(bitmap, Vec::new()))
    }

    unsafe fn shell(path: &str) -> Option<Self> {
        if std::path::Path::new(path)
            .file_name()
            .and_then(|f| f.to_str())
            .is_some_and(|f| f.eq_ignore_ascii_case("calc.exe"))
        {
            if let Some(icon) =
                Self::shell_raw("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")
            {
                return Some(icon);
            }
        }
        Self::shell_raw(path)
    }

    unsafe fn shell_raw(path: &str) -> Option<Self> {
        let name = wide(path);
        let mut pidl = null_mut();
        let mut info: SHFILEINFOW = zeroed();
        let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
        let key = if path.starts_with("shell:") {
            if SHParseDisplayName(name.as_ptr(), null_mut(), &mut pidl, 0, null_mut()) < 0 {
                return None;
            }
            flags |= SHGFI_PIDL;
            pidl.cast_const().cast()
        } else {
            name.as_ptr()
        };
        SHGetFileInfoW(key, 0, &mut info, size_of::<SHFILEINFOW>() as u32, flags);
        CoTaskMemFree(pidl.cast());
        let icon = Self::copy(info.hIcon);
        if !info.hIcon.is_null() {
            DestroyIcon(info.hIcon);
        }
        icon
    }

    unsafe fn window(h: HWND) -> Option<Self> {
        // The window owns these handles. Copy the image without destroying the original.
        let mut icon = 0;
        SendMessageTimeoutW(
            h,
            WM_GETICON,
            ICON_BIG as usize,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            25,
            &mut icon,
        );
        if icon == 0 {
            icon = GetClassLongPtrW(h, GCLP_HICON);
        }
        if icon == 0 {
            icon = GetClassLongPtrW(h, GCLP_HICONSM);
        }
        Self::copy(icon as HICON)
    }
}
impl Entry {
    fn icon_key(&self) -> (bool, usize) {
        match self.window {
            Some((hwnd, _)) => (true, hwnd as usize),
            None => (false, self.app.unwrap_or_default()),
        }
    }
}

pub unsafe fn tray_icon() -> HICON {
    LoadImageW(
        GetModuleHandleW(null()),
        101usize as *const u16,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_DEFAULTCOLOR,
    ) as HICON
}
struct Canvas(*mut GpGraphics, *mut GpStringFormat, *mut GpSolidFill);
impl Canvas {
    unsafe fn brush(&self, col: u32) -> *mut GpBrush {
        GdipSetSolidFillColor(self.2, col);
        self.2.cast()
    }
    // Build one annular slice in local coordinates. The four tangent arcs
    // round the corners while preserving a constant 5 DIP gap along each side.
    unsafe fn slice(&self, angle: f32, lift: f32, color: u32, half: f32) {
        let (inner, outer) = (INNER, OUTER);
        let mut saved = 0;
        GdipSaveGraphics(self.0, &mut saved);
        GdipRotateWorldTransform(self.0, angle, MatrixOrderPrepend);
        GdipTranslateWorldTransform(self.0, lift, 0., MatrixOrderPrepend);

        let mut path = null_mut();
        GdipCreatePath(FillModeWinding, &mut path);
        let arc = |x: f32, y: f32, r: f32, start: f32, sweep: f32| {
            GdipAddPathArc(path, x - r, y - r, r * 2., r * 2., start, sweep);
        };
        let corner = |radius: f32, fillet: f32| {
            let angle = half.to_radians() - ((fillet + 2.5) / radius).asin();
            (
                radius * angle.cos(),
                radius * angle.sin(),
                angle.to_degrees(),
            )
        };
        let (x, y, a) = corner(outer - 14., 14.);
        let (u, v, b) = corner(inner + 10., 10.);
        arc(0., 0., outer, -a, 2. * a);
        arc(x, y, 14., a, (90. + half) - a);
        arc(u, v, 10., 90. + half, (90. - half) + b);
        arc(0., 0., inner, b, -2. * b);
        arc(u, -v, 10., 180. - b, (90. - half) + b);
        arc(x, -y, 14., 270. - half, (90. + half) - a);
        GdipClosePathFigure(path);
        GdipFillPath(self.0, self.brush(color), path);
        GdipDeletePath(path);
        GdipRestoreGraphics(self.0, saved);
    }
    unsafe fn circle(&self, r: f32, c: u32) {
        GdipFillEllipse(self.0, self.brush(c), -r, -r, r * 2., r * 2.);
    }
    unsafe fn pill(&self, w: f32, y: f32, h: f32, c: u32) {
        let x = w / 2.;
        let top = y - h / 2.;
        let mut path = null_mut();
        GdipCreatePath(FillModeWinding, &mut path);
        GdipAddPathArc(path, -x, top, h, h, 90., 180.);
        GdipAddPathArc(path, x - h, top, h, h, -90., 180.);
        GdipClosePathFigure(path);
        GdipFillPath(self.0, self.brush(c), path);
        GdipDeletePath(path);
    }
    unsafe fn label(&self, x: f32, y: f32, size: f32, color: u32, text: &str, icon: bool) {
        let mut fam = null_mut();
        let mut font = null_mut();
        let face = if icon {
            w!("Segoe MDL2 Assets")
        } else if size >= 15. {
            w!("Segoe UI Variable Text Semibold")
        } else {
            w!("Segoe UI Variable Text")
        };
        if GdipCreateFontFamilyFromName(face, null_mut(), &mut fam) != 0 {
            GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut fam);
        }
        GdipCreateFont(fam, size, 0, UnitPixel, &mut font);
        let pos = if icon {
            RectF {
                X: x,
                Y: y,
                Width: 0.,
                Height: 0.,
            }
        } else {
            let width = chip_width(text) - 10.;
            RectF {
                X: x - width / 2.,
                Y: y - 12.,
                Width: width,
                Height: 24.,
            }
        };
        let text = wide(text);
        GdipDrawString(
            self.0,
            text.as_ptr(),
            -1,
            font,
            &pos,
            self.1,
            self.brush(color),
        );
        GdipDeleteFont(font);
        GdipDeleteFontFamily(fam);
    }
}
fn mix(from: u32, to: u32, t: f32) -> u32 {
    let mut result = 0;
    for (i, (a, b)) in from
        .to_le_bytes()
        .into_iter()
        .zip(to.to_le_bytes())
        .enumerate()
    {
        let channel = a as f32 + (b as f32 - a as f32) * t;
        result |= (channel.round() as u32) << (8 * i);
    }
    result
}
fn chip_width(text: &str) -> f32 {
    (text.chars().count() as f32 * 8.4 + 26.).clamp(56., 132.)
}
impl State {
    fn fan_progress(&self) -> f32 {
        if !self.motion.enabled {
            return 1.;
        }
        self.fan.as_ref().map_or(1., |f| {
            1. - (1. - (f.started.elapsed().as_secs_f32() * self.layout.speed / 0.19).min(1.))
                .powi(3)
        })
    }
    unsafe fn paint(&self, c: &Canvas) {
        let step = 360. / self.slots() as f32;
        if let Some(f) = &self.fan {
            // Keep the crossing from the parent to its children clickable.
            GdipFillPie(
                c.0,
                c.brush(0x01000000),
                -HALF,
                -HALF,
                2. * HALF,
                2. * HALF,
                f.slot as f32 * step - 133.,
                86.,
            );
        }
        // Almost invisible backing captures clicks through the transparent gaps.
        c.circle(OUTER + LIFT, 0x01000000);
        let pages = ["\u{e718}", "\u{e81c}", "\u{e735}", "\u{e737}"];
        for i in 0..self.slots() {
            let angle = i as f32 * step - 90.;
            let t = self.motion.weights[i];
            let base = if self.clear {
                (self.layout.opacity << 24) | 0x22202d
            } else {
                0xff22202d
            };
            let color = if i >= self.count() {
                0x7522202d
            } else {
                mix(base, self.layout.accent, t)
            };
            c.slice(angle, LIFT * t, color, step / 2.);
            let radius = (OUTER + INNER) * 0.5 + LIFT * t;
            let x = angle.to_radians().cos() * radius;
            let y = angle.to_radians().sin() * radius;
            let brightness =
                ((color >> 16) & 255) * 299 + ((color >> 8) & 255) * 587 + (color & 255) * 114;
            let ink = if brightness > 140000 { DARK } else { WHITE };
            if self.controls {
                let glyph = if i < 4 { pages[i] } else { TOOLS[i - 4].0 };
                c.label(x, y, 32. + 2. * t, ink, glyph, true);
            } else if let Some(e) = self.items.get(self.offset + i) {
                if self.parent(i) {
                    c.label(x, y, 31., ink, &e.glyph, true);
                    let dot = OUTER - 17. + LIFT * t;
                    for off in [-3., 0., 3.] {
                        let a = (angle + off).to_radians();
                        GdipFillEllipse(
                            c.0,
                            c.brush(ink),
                            dot * a.cos() - 2.,
                            dot * a.sin() - 2.,
                            4.,
                            4.,
                        );
                    }
                } else if let Some(Some(icon)) = self
                    .icons
                    .get(&e.icon_key())
                    .filter(|_| e.app.is_some() || e.window.is_some())
                {
                    let d = self.layout.icon + 3. * t;
                    GdipDrawImageRect(c.0, icon.0.cast(), x - d / 2., y - d / 2., d, d);
                } else {
                    c.label(x, y, 34. + 2. * t, ink, &e.glyph, true);
                }
            }
        }

        if let Some(f) = &self.fan {
            let t = self.fan_progress();
            for (i, e) in f.visible().iter().enumerate() {
                if t < 0.025 {
                    continue;
                }
                let (x, y) = fan_xy(
                    f.slot,
                    i,
                    f.visible().len(),
                    t,
                    &self.motion.children,
                    self.slots(),
                );
                let emphasis = self.motion.children[i];
                let r = (42. + self.layout.pop * emphasis) * t;
                if let Some(Some(icon)) = self
                    .icons
                    .get(&e.icon_key())
                    .filter(|_| e.app.is_some() || e.window.is_some())
                {
                    GdipDrawImageRect(c.0, icon.0.cast(), x - r / 2., y - r / 2., r, r);
                } else {
                    c.label(
                        x,
                        y,
                        r * 0.74,
                        mix(WHITE, self.layout.accent, emphasis),
                        &e.glyph,
                        true,
                    )
                }
            }
        }
        let selected = self.selected;
        let caption = if let Some(f) = &self.fan {
            if let Some(i) = f.child {
                f.visible()[i].name.clone()
            } else if f.items.is_empty() {
                if self.layout.slots[f.slot].kind == "open" {
                    "No windows"
                } else {
                    "No history"
                }
                .into()
            } else if f.items.len() > f.limit {
                format!(
                    "{} {}/{}",
                    self.items[f.slot].name.clone(),
                    f.page + 1,
                    f.items.len().div_ceil(f.limit)
                )
            } else {
                self.items[f.slot].name.clone().into()
            }
        } else if self.controls {
            match selected {
                Some(i) if i < 4 => TABS[i],
                Some(i) => TOOLS[i - 4].1,
                None => "Controls",
            }
            .to_owned()
        } else if let Some(e) = selected.and_then(|i| self.items.get(self.offset + i)) {
            e.name.clone()
        } else if self.items.is_empty() {
            if !self.search.is_empty() {
                "No matches"
            } else if self.tab == 3 {
                "No windows"
            } else {
                "No history"
            }
            .into()
        } else if !self.home() && self.items.len() > 8 {
            format!(
                "{} {}/{}",
                TABS.get(self.tab).copied().unwrap_or("Results"),
                1 + self.offset / 8,
                self.items.len().div_ceil(8)
            )
        } else {
            TABS.get(self.tab).copied().unwrap_or("Arcis").into()
        };
        let paging = self
            .fan
            .as_ref()
            .is_some_and(|f| f.child.is_none() && f.items.len() > f.limit);
        let searching = !self.controls && !self.search.is_empty();
        let two_lines = searching || paging;
        let w = if two_lines {
            130.
        } else {
            chip_width(&caption)
        };
        c.pill(w, 0., if two_lines { 52. } else { 32. }, PANEL);
        if searching {
            c.label(0., -11., 13., self.layout.accent, &self.search, false);
        }
        if paging {
            c.label(0., 11., 13., self.layout.accent, "Click for more", false);
        }
        let size = if caption.chars().count() > 11 {
            14.
        } else {
            16.
        };
        c.label(
            0.,
            if searching {
                9.
            } else if paging {
                -10.
            } else {
                0.
            },
            size,
            WHITE,
            &caption,
            false,
        );
    }
    pub unsafe fn render(&mut self, hwnd: HWND) -> bool {
        self.sync_fan();
        let children = self.fan.as_ref().map_or(&[][..], |f| f.visible());
        for entry in self
            .items
            .iter()
            .skip(self.offset)
            .take(self.slots())
            .chain(children)
        {
            if entry.window.is_none() && entry.app.is_none() {
                continue;
            }
            self.icons
                .entry(entry.icon_key())
                .or_insert_with(|| match entry.window {
                    Some((h, _)) => Icon::window(h),
                    None => entry.app.and_then(|i| Icon::shell(&self.lib.apps[i].path)),
                });
        }
        let (mut reveal, moving) = self.motion.advance(
            self.selected,
            self.fan.as_ref().and_then(|f| f.child),
            self.started.elapsed().as_secs_f32(),
        );
        let moving = moving || self.fan_progress() < 1.;
        if moving && !self.motion.ticking {
            self.motion.ticking = SetTimer(hwnd, 2, 10, None) != 0;
            if !self.motion.ticking {
                self.motion.enabled = false;
                reveal = self
                    .motion
                    .advance(self.selected, self.fan.as_ref().and_then(|f| f.child), 1.)
                    .0;
            }
        } else if !moving && self.motion.ticking {
            KillTimer(hwnd, 2);
            self.motion.ticking = false;
        }
        let size = SIZE {
            cx: (2. * HALF * self.scale).round() as i32,
            cy: (2. * HALF * self.scale).round() as i32,
        };
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.cx,
            biHeight: -size.cy,
            biPlanes: 1,
            biBitCount: 32,
            ..zeroed()
        };
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() {
            DeleteDC(dc);
            return false;
        }
        let old = SelectObject(dc, dib);
        let mut bmp = null_mut();
        let mut g = null_mut();
        let mut fmt = null_mut();
        let mut brush = null_mut();
        // GDI+ PixelFormat32bppPARGB matches the premultiplied layered-window surface.
        GdipCreateBitmapFromScan0(
            size.cx,
            size.cy,
            size.cx * 4,
            0xE200B,
            bits.cast(),
            &mut bmp,
        );
        GdipGetImageGraphicsContext(bmp.cast(), &mut g);
        GdipGraphicsClear(g, 0);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
        GdipScaleWorldTransform(g, self.scale, self.scale, MatrixOrderPrepend);
        GdipTranslateWorldTransform(g, HALF, HALF, MatrixOrderPrepend);
        let zoom = 0.965 + 0.035 * reveal;
        GdipScaleWorldTransform(g, zoom, zoom, MatrixOrderPrepend);
        GdipCreateStringFormat(0, 0, &mut fmt);
        GdipSetStringFormatFlags(fmt, StringFormatFlagsNoWrap);
        GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
        GdipSetStringFormatAlign(fmt, StringAlignmentCenter);
        GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
        GdipCreateSolidFill(WHITE, &mut brush);
        self.paint(&Canvas(g, fmt, brush));
        GdipDeleteBrush(brush.cast());
        GdipDeleteStringFormat(fmt);
        GdipDeleteGraphics(g);
        GdipDisposeImage(bmp.cast());
        #[cfg(test)]
        if hwnd.is_null() {
            let alpha =
                |x: usize, y: usize| *bits.cast::<u8>().add((y * size.cx as usize + x) * 4 + 3);
            assert_eq!(alpha(0, 0), 0);
            assert_eq!(alpha(332, 280), 1); // open center
            assert_eq!(alpha(332, 152), self.layout.opacity as u8); // smoked tile
            assert_eq!(alpha(332, 512), 255); // selected tile
            assert_eq!(alpha(385, 204), 1); // space between N and NE
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (85. + 170. * reveal).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &self.pos,
            &size,
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        DeleteObject(dib);
        DeleteDC(dc);
        ok != 0
    }
}
#[test]
fn selection_settles() {
    let mut m = Motion {
        speed: 1.,
        enabled: true,
        ..Motion::default()
    };
    for slot in [Some(1), Some(7), None] {
        let mut moving = true;
        for _ in 0..16 {
            m.last = Some(std::time::Instant::now() - std::time::Duration::from_millis(16));
            moving = m.advance(slot, slot.filter(|i| *i < CAP), 1.).1;
        }
        assert!(!moving);
        for (i, v) in m.weights.iter().enumerate() {
            assert_eq!(*v, if slot == Some(i) { 1. } else { 0. });
        }
    }
}

#[test]
fn transparent_frame() {
    unsafe {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..zeroed()
        };
        assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
        let com = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32);
        let mut state = State::new();
        state.refresh();
        state.selected = Some(4);
        // Reduced motion should settle without a timer.
        state.render(null_mut());
        assert_eq!(state.motion.weights[4], 1.);
        assert!(!state.motion.ticking);
        drop(state);
        if com >= 0 {
            CoUninitialize();
        }
        GdiplusShutdown(token);
    }
}
