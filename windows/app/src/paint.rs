//! Draws with Direct2D on the processor into a picture in memory. No browser and no graphics card, so it costs almost nothing.
use std::collections::HashMap;
use windows::core::{w, Interface, Result, HSTRING};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn grown(&self, by: f32) -> Area {
        Area::new(self.x - by, self.y - by, self.w + by * 2.0, self.h + by * 2.0)
    }

    pub fn with(&self, other: Area) -> Area {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Area::new(x, y, (self.x + self.w).max(other.x + other.w) - x, (self.y + self.h).max(other.y + other.h) - y)
    }

    fn rect(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

/// A colour such as 0xffb357, and how solid it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour(pub u32, pub f32);

pub const AMBER: Colour = Colour(0xffb357, 1.0);
pub const LIGHT: Colour = Colour(0xedf2fa, 1.0);
pub const ICE: Colour = Colour(0x7dbaff, 1.0);
pub const EMBER: Colour = Colour(0xff6b5c, 1.0);
pub const DIM: Colour = Colour(0x949eb0, 1.0);

impl Colour {
    pub fn solid(self, share: f32) -> Colour {
        Colour(self.0, self.1 * share)
    }

    /// Amber, light and ice: the horizon that runs through Kavra.
    pub fn horizon(share: f32) -> Colour {
        let (from, to, part) = if share < 0.5 { (AMBER, LIGHT, share * 2.0) } else { (LIGHT, ICE, share * 2.0 - 1.0) };
        let mix = |shift: u32| {
            let (a, b) = ((from.0 >> shift & 255) as f32, (to.0 >> shift & 255) as f32);
            ((a + (b - a) * part).round() as u32) << shift
        };
        Colour(mix(16) | mix(8) | mix(0), 1.0)
    }

    fn raw(self) -> D2D1_COLOR_F {
        let part = |shift: u32| (self.0 >> shift & 255) as f32 / 255.0;
        D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: self.1 }
    }
}

#[derive(Clone, Debug)]
pub enum Ink {
    Flat(Colour),
    /// Colours along a line from one point to another.
    Blend((f32, f32), (f32, f32), Vec<(f32, Colour)>),
}

impl From<Colour> for Ink {
    fn from(colour: Colour) -> Ink {
        Ink::Flat(colour)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub size: f32,
    pub weight: i32,
    pub side: Side,
    pub wrap: bool,
    /// Every letter is equally wide, for code.
    pub code: bool,
}

pub fn font(size: f32, weight: i32) -> Font {
    Font { size, weight, side: Side::Left, wrap: false, code: false }
}

impl Font {
    pub fn side(self, side: Side) -> Font {
        Font { side, ..self }
    }

    pub fn code(self) -> Font {
        Font { code: true, ..self }
    }

    pub fn wrap(self) -> Font {
        Font { wrap: true, ..self }
    }
}

pub enum Step {
    Line(f32, f32),
    /// A corner: the point it bends towards and the point it ends at.
    Bend(f32, f32, f32, f32),
}

/// Straight pixels, four bytes each: red, green, blue, solidity.
#[derive(Clone)]
pub struct Pixels {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Pixels {
    /// Averages the picture down. Icons come much bigger than they are shown.
    fn small(&self, size: u32) -> Pixels {
        if self.width <= size || self.height <= size {
            return self.clone();
        }
        let mut data = Vec::with_capacity((size * size * 4) as usize);
        let edge = |at: u32, all: u32| (u64::from(at) * u64::from(all) / u64::from(size)) as u32;
        for y in 0..size {
            for x in 0..size {
                let (mut sum, mut count) = ([0u32; 4], 0);
                for row in edge(y, self.height)..edge(y + 1, self.height).max(edge(y, self.height) + 1) {
                    for column in edge(x, self.width)..edge(x + 1, self.width).max(edge(x, self.width) + 1) {
                        let at = ((row * self.width + column) * 4) as usize;
                        let solid = u32::from(self.data[at + 3]);
                        for (part, sum) in sum.iter_mut().enumerate().take(3) {
                            *sum += u32::from(self.data[at + part]) * solid;
                        }
                        sum[3] += solid;
                        count += 1;
                    }
                }
                let solid = sum[3].max(1);
                data.extend([(sum[0] / solid) as u8, (sum[1] / solid) as u8, (sum[2] / solid) as u8, (sum[3] / count) as u8]);
            }
        }
        Pixels { data, width: size, height: size }
    }
}

pub struct Paint {
    factory: ID2D1Factory,
    writer: IDWriteFactory,
    target: Option<ID2D1DCRenderTarget>,
    memory: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    room: SIZE,
    used: SIZE,
    scale: f32,
    /// How solid everything is that comes next.
    pub fade: f32,
    family: HSTRING,
    formats: HashMap<(u32, i32, Side, bool, bool), IDWriteTextFormat>,
    pictures: HashMap<(String, u32), ID2D1Bitmap>,
}

impl Paint {
    pub fn new() -> Result<Paint> {
        unsafe {
            let writer: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            writer.GetSystemFontCollection(&mut fonts, false)?;
            let (mut at, mut found) = (0, false.into());
            if let Some(fonts) = fonts {
                let _ = fonts.FindFamilyName(w!("Segoe UI Variable Text"), &mut at, &mut found);
            }
            Ok(Paint {
                factory: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                writer,
                target: None,
                memory: CreateCompatibleDC(None),
                bitmap: HBITMAP::default(),
                bits: std::ptr::null_mut(),
                room: SIZE::default(),
                used: SIZE::default(),
                scale: 1.0,
                fade: 1.0,
                family: HSTRING::from(if found.as_bool() { "Segoe UI Variable Text" } else { "Segoe UI" }),
                formats: HashMap::new(),
                pictures: HashMap::new(),
            })
        }
    }

    /// Starts an empty picture of this part of the scene.
    pub fn begin(&mut self, scene: Area, scale: f32) -> Result<()> {
        let size = SIZE { cx: (scene.w * scale).ceil().max(1.0) as i32, cy: (scene.h * scale).ceil().max(1.0) as i32 };
        unsafe {
            if size.cx > self.room.cx || size.cy > self.room.cy || self.room.cx * self.room.cy > size.cx * size.cy * 3 {
                let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.cx, biHeight: -size.cy, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(Some(self.memory), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
                SelectObject(self.memory, bitmap.into());
                if !self.bitmap.is_invalid() {
                    let _ = DeleteObject(self.bitmap.into());
                }
                (self.bitmap, self.bits, self.room) = (bitmap, bits as *mut u8, size);
            }
            if self.target.is_none() {
                let about = D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                };
                let target = self.factory.CreateDCRenderTarget(&about)?;
                target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                self.target = Some(target);
            }
            (self.used, self.scale) = (size, scale);
            let target = self.target()?;
            target.BindDC(self.memory, &RECT { left: 0, top: 0, right: self.room.cx, bottom: self.room.cy })?;
            target.BeginDraw();
            target.SetTransform(&Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: -scene.x * scale, M32: -scene.y * scale });
            target.Clear(Some(&D2D1_COLOR_F::default()));
        }
        Ok(())
    }

    pub fn end(&mut self) -> Result<()> {
        let done = unsafe { self.target()?.EndDraw(None, None) };
        if done.is_err() {
            self.target = None;
            self.pictures.clear();
        }
        done
    }

    /// Puts the finished picture on the screen as a window of its own shape. Clicks beside the shape go to what is behind it.
    pub fn show(&self, window: HWND, at: POINT) -> Result<()> {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(window, None, Some(&at), Some(&self.used), Some(self.memory), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) }
    }

    pub fn pixels(&self) -> Pixels {
        let (width, height) = (self.used.cx as usize, self.used.cy as usize);
        let mut data = Vec::with_capacity(width * height * 4);
        for row in 0..height {
            let line = unsafe { std::slice::from_raw_parts(self.bits.add(row * self.room.cx as usize * 4), width * 4) };
            data.extend(line.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]]));
        }
        Pixels { data, width: width as u32, height: height as u32 }
    }

    fn target(&self) -> Result<&ID2D1DCRenderTarget> {
        self.target.as_ref().ok_or_else(windows::core::Error::empty)
    }

    fn brush(&self, ink: &Ink) -> Option<ID2D1Brush> {
        let target = self.target.as_ref()?;
        unsafe {
            match ink {
                Ink::Flat(colour) => target.CreateSolidColorBrush(&colour.solid(self.fade).raw(), None).ok()?.cast().ok(),
                Ink::Blend(from, to, stops) => {
                    let stops: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|(position, colour)| D2D1_GRADIENT_STOP { position: *position, color: colour.solid(self.fade).raw() }).collect();
                    let stops = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
                    let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: from.0, Y: from.1 }, endPoint: Vector2 { X: to.0, Y: to.1 } };
                    target.CreateLinearGradientBrush(&line, None, &stops).ok()?.cast().ok()
                }
            }
        }
    }

    pub fn fill(&self, area: Area, round: f32, ink: impl Into<Ink>) {
        let (Some(target), Some(brush)) = (&self.target, self.brush(&ink.into())) else { return };
        unsafe {
            if round > 0.0 {
                target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: area.rect(), radiusX: round, radiusY: round }, &brush);
            } else {
                target.FillRectangle(&area.rect(), &brush);
            }
        }
    }

    pub fn frame(&self, area: Area, round: f32, width: f32, ink: impl Into<Ink>) {
        let (Some(target), Some(brush)) = (&self.target, self.brush(&ink.into())) else { return };
        unsafe { target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: area.grown(-width / 2.0).rect(), radiusX: round, radiusY: round }, &brush, width, None) };
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, ink: impl Into<Ink>) {
        let (Some(target), Some(brush)) = (&self.target, self.brush(&ink.into())) else { return };
        unsafe { target.DrawLine(Vector2 { X: from.0, Y: from.1 }, Vector2 { X: to.0, Y: to.1 }, &brush, width, None) };
    }

    /// A soft shadow made of a few thin layers.
    pub fn shadow(&self, area: Area, round: f32, size: f32, solid: f32) {
        let layers = 7;
        for layer in 0..layers {
            let out = size * (1.0 - layer as f32 / layers as f32);
            let place = Area::new(area.x - out, area.y - out + size * 0.3, area.w + out * 2.0, area.h + out * 2.0 - size * 0.15);
            self.fill(place, round + out, Colour(0, solid / layers as f32));
        }
    }

    pub fn shape(&self, start: (f32, f32), steps: &[Step], ink: impl Into<Ink>) {
        let (Some(target), Some(brush)) = (&self.target, self.brush(&ink.into())) else { return };
        let draw = || -> Result<()> {
            unsafe {
                let path = self.factory.CreatePathGeometry()?;
                let pen = path.Open()?;
                pen.BeginFigure(Vector2 { X: start.0, Y: start.1 }, D2D1_FIGURE_BEGIN_FILLED);
                let mut now = start;
                for step in steps {
                    match *step {
                        Step::Line(x, y) => {
                            pen.AddLine(Vector2 { X: x, Y: y });
                            now = (x, y);
                        }
                        Step::Bend(cx, cy, x, y) => {
                            let near = |from: f32, corner: f32| from + (corner - from) * 0.552;
                            pen.AddBezier(&D2D1_BEZIER_SEGMENT { point1: Vector2 { X: near(now.0, cx), Y: near(now.1, cy) }, point2: Vector2 { X: near(x, cx), Y: near(y, cy) }, point3: Vector2 { X: x, Y: y } });
                            now = (x, y);
                        }
                    }
                }
                pen.EndFigure(D2D1_FIGURE_END_CLOSED);
                pen.Close()?;
                target.FillGeometry(&path, &brush, None);
            }
            Ok(())
        };
        let _ = draw();
    }

    /// Everything until `unclip` shows only inside this area.
    pub fn clip(&self, area: Area) {
        if let Some(target) = &self.target {
            unsafe { target.PushAxisAlignedClip(&area.rect(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        }
    }

    pub fn unclip(&self) {
        if let Some(target) = &self.target {
            unsafe { target.PopAxisAlignedClip() };
        }
    }

    /// Keeps a picture ready in the biggest size it is shown in.
    pub fn picture(&mut self, name: &str, pixels: &Pixels, size: f32) -> Option<ID2D1Bitmap> {
        let size = (size * self.scale).ceil() as u32;
        let key = (name.to_string(), size);
        if let Some(known) = self.pictures.get(&key) {
            return Some(known.clone());
        }
        self.pictures.retain(|(known, _), _| known != name);
        let mut small = pixels.small(size);
        for pixel in small.data.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            for at in 0..3 {
                pixel[at] = (u32::from(pixel[at]) * u32::from(pixel[3]) / 255) as u8;
            }
        }
        let about = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        let bitmap = unsafe { self.target.as_ref()?.CreateBitmap(D2D_SIZE_U { width: small.width, height: small.height }, Some(small.data.as_ptr() as *const _), small.width * 4, &about).ok()? };
        self.pictures.insert(key, bitmap.clone());
        Some(bitmap)
    }

    pub fn put(&self, picture: &ID2D1Bitmap, area: Area, solid: f32) {
        if let Some(target) = &self.target {
            unsafe { target.DrawBitmap(picture, Some(&area.rect()), solid * self.fade, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
    }

    fn format(&mut self, font: Font) -> Option<IDWriteTextFormat> {
        let key = ((font.size * 4.0) as u32, font.weight, font.side, font.wrap, font.code);
        if let Some(known) = self.formats.get(&key) {
            return Some(known.clone());
        }
        let code = HSTRING::from("Consolas");
        unsafe {
            let format = self.writer.CreateTextFormat(if font.code { &code } else { &self.family }, None, DWRITE_FONT_WEIGHT(font.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, font.size, w!("")).ok()?;
            let side: DWRITE_TEXT_ALIGNMENT = match font.side {
                Side::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Side::Middle => DWRITE_TEXT_ALIGNMENT_CENTER,
                Side::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = format.SetTextAlignment(side);
            let _ = format.SetParagraphAlignment(if font.wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER });
            let _ = format.SetWordWrapping(if font.wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if !font.wrap {
                if let Ok(dots) = self.writer.CreateEllipsisTrimmingSign(&format) {
                    let _ = format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots);
                }
            }
            self.formats.insert(key, format.clone());
            Some(format)
        }
    }

    fn layout(&mut self, text: &str, font: Font, width: f32, height: f32) -> Option<IDWriteTextLayout> {
        let format = self.format(font)?;
        let words: Vec<u16> = text.encode_utf16().collect();
        unsafe { self.writer.CreateTextLayout(&words, &format, width.max(0.0), height.max(0.0)).ok() }
    }

    /// The width of a line of text, and the height it takes when it may wrap at this width.
    pub fn measure(&mut self, text: &str, font: Font, width: f32) -> (f32, f32) {
        let mut size = DWRITE_TEXT_METRICS::default();
        if let Some(layout) = self.layout(text, font, width, 10_000.0) {
            unsafe {
                let _ = layout.GetMetrics(&mut size);
            }
        }
        (size.widthIncludingTrailingWhitespace, size.height)
    }

    /// One line stands in the middle of the area's height and ends in dots when it is too long.
    pub fn text(&mut self, text: &str, area: Area, font: Font, colour: Colour) {
        let Some(layout) = self.layout(text, font, area.w, area.h) else { return };
        let (Some(target), Some(brush)) = (&self.target, self.brush(&colour.into())) else { return };
        unsafe { target.DrawTextLayout(Vector2 { X: area.x, Y: area.y }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP) };
    }
}
