//! Films the screen for the phone: H.264 from Windows' own encoder, or single pictures where the phone or Windows cannot do that.
use kavra_core::live::{colours, pack};
use std::mem::ManuallyDrop;
use windows::core::{Interface, Result, BOOL};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapEncoder, BitmapPixelFormat};
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{DrawIconEx, GetCursorInfo, GetIconInfo, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO};

/// Every screen, the main one first.
pub fn screens() -> Vec<RECT> {
    unsafe extern "system" fn found(monitor: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        let mut about = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut about).as_bool() {
            (*(all.0 as *mut Vec<(bool, RECT)>)).push((about.dwFlags & 1 == 0, about.rcMonitor));
        }
        true.into()
    }
    let mut all: Vec<(bool, RECT)> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(found), LPARAM(&mut all as *mut _ as isize)) };
    all.sort_by_key(|(other, place)| (*other, place.left, place.top));
    all.into_iter().map(|(_, place)| place).collect()
}

/// One screen, read again and again into the same memory.
pub struct Eye {
    pub place: RECT,
    screen: HDC,
    paper: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u8,
    before: Vec<u8>,
}

impl Eye {
    pub fn new(place: RECT) -> Option<Eye> {
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        if width < 16 || height < 16 {
            return None;
        }
        unsafe {
            let screen = GetDC(None);
            let paper = CreateCompatibleDC(Some(screen));
            let about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut pixels = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(screen), &about, DIB_RGB_COLORS, &mut pixels, None, 0) else {
                let _ = DeleteDC(paper);
                ReleaseDC(None, screen);
                return None;
            };
            let old = SelectObject(paper, bitmap.into());
            Some(Eye { place, screen, paper, bitmap, old, pixels: pixels as *mut u8, before: Vec::new() })
        }
    }

    pub fn size(&self) -> (usize, usize) {
        ((self.place.right - self.place.left) as usize, (self.place.bottom - self.place.top) as usize)
    }

    /// Looks, and says whether it could, and whether anything is different now.
    pub fn look(&mut self) -> Option<bool> {
        let (width, height) = self.size();
        unsafe {
            BitBlt(self.paper, 0, 0, width as i32, height as i32, Some(self.screen), self.place.left, self.place.top, SRCCOPY).ok()?;
            self.pointer();
            let _ = GdiFlush();
        }
        let now = self.pixels();
        let new = now != self.before.as_slice();
        if new {
            let copy = now.to_vec();
            self.before = copy;
        }
        Some(new)
    }

    /// Windows leaves the mouse out of the picture.
    unsafe fn pointer(&self) {
        let mut about = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        let mut icon = ICONINFO::default();
        if GetCursorInfo(&mut about).is_err() || about.flags != CURSOR_SHOWING || GetIconInfo(about.hCursor.into(), &mut icon).is_err() {
            return;
        }
        let POINT { x, y } = about.ptScreenPos;
        let _ = DrawIconEx(self.paper, x - self.place.left - icon.xHotspot as i32, y - self.place.top - icon.yHotspot as i32, about.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
        let _ = DeleteObject(icon.hbmMask.into());
        let _ = DeleteObject(icon.hbmColor.into());
    }

    pub fn pixels(&self) -> &[u8] {
        let (width, height) = self.size();
        unsafe { std::slice::from_raw_parts(self.pixels, width * height * 4) }
    }
}

impl Drop for Eye {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.paper, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.paper);
            ReleaseDC(None, self.screen);
        }
    }
}

/// As big as the phone can use: 1920 wide at most, and even, because the encoder wants that.
pub fn fit((width, height): (usize, usize), most: usize) -> (usize, usize) {
    let wide = width.min(most) & !1;
    (wide, (height * wide / width).max(2) & !1)
}

pub struct Coder {
    encoder: IMFTransform,
    size: (usize, usize),
    colours: Vec<u8>,
    time: i64,
    room: u32,
}

impl Coder {
    pub fn new(size: (usize, usize), bits: u32, rate: u32) -> Result<Coder> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let encoder: IMFTransform = CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(api) = encoder.cast::<ICodecAPI>() {
                let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                let _ = api.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32));
                let _ = api.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(100_000u32));
                let _ = api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
            }
            let kind = |format| -> Result<IMFMediaType> {
                let kind = MFCreateMediaType()?;
                kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                kind.SetGUID(&MF_MT_SUBTYPE, format)?;
                kind.SetUINT64(&MF_MT_FRAME_SIZE, (size.0 as u64) << 32 | size.1 as u64)?;
                kind.SetUINT64(&MF_MT_FRAME_RATE, u64::from(rate) << 32 | 1)?;
                kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
                kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                Ok(kind)
            };
            let out = kind(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32)?;
            encoder.SetOutputType(0, &out, 0)?;
            encoder.SetInputType(0, &kind(&MFVideoFormat_NV12)?, 0)?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            encoder.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            let room = encoder.GetOutputStreamInfo(0)?.cbSize.max((size.0 * size.1 * 3 / 2) as u32);
            Ok(Coder { encoder, size, colours: Vec::new(), time: 0, room })
        }
    }

    pub fn tune(&self, bits: u32) {
        if let Ok(api) = self.encoder.cast::<ICodecAPI>() {
            let _ = unsafe { api.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(bits)) };
        }
    }

    /// Gives the shape of the film when it is new, and the pictures, each with a word on whether it stands on its own.
    pub fn film(&mut self, eye: &Eye, whole: bool, passed: i64) -> Result<Vec<(Option<Vec<u8>>, Vec<u8>, bool)>> {
        colours(eye.pixels(), eye.size(), &mut self.colours, self.size);
        unsafe {
            if whole {
                if let Ok(api) = self.encoder.cast::<ICodecAPI>() {
                    api.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32))?;
                }
            }
            let buffer = MFCreateMemoryBuffer(self.colours.len() as u32)?;
            let mut place = std::ptr::null_mut();
            buffer.Lock(&mut place, None, None)?;
            std::ptr::copy_nonoverlapping(self.colours.as_ptr(), place, self.colours.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(self.colours.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            // In steps of 100 nanoseconds.
            self.time += passed.max(1);
            sample.SetSampleTime(self.time)?;
            sample.SetSampleDuration(passed.max(1))?;
            self.encoder.ProcessInput(0, &sample, 0)?;
            let mut all = Vec::new();
            loop {
                let (sample, buffer) = (MFCreateSample()?, MFCreateMemoryBuffer(self.room)?);
                sample.AddBuffer(&buffer)?;
                let mut out = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(Some(sample)), ..Default::default() }];
                let mut state = 0;
                let done = self.encoder.ProcessOutput(0, &mut out, &mut state);
                ManuallyDrop::drop(&mut out[0].pSample);
                ManuallyDrop::drop(&mut out[0].pEvents);
                match done {
                    Err(trouble) if trouble.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(all),
                    Err(trouble) => return Err(trouble),
                    Ok(()) => {
                        let (mut place, mut size) = (std::ptr::null_mut(), 0);
                        buffer.Lock(&mut place, None, Some(&mut size))?;
                        let (shape, body, key) = pack(std::slice::from_raw_parts(place, size as usize));
                        buffer.Unlock()?;
                        if !body.is_empty() {
                            all.push((shape, body, key));
                        }
                    }
                }
            }
        }
    }
}

impl Drop for Coder {
    fn drop(&mut self) {
        let _ = unsafe { MFShutdown() };
    }
}

/// One picture, for a phone that cannot play a film.
pub fn still(eye: &Eye, most: usize) -> Result<Vec<u8>> {
    let ((width, height), (w, h)) = (eye.size(), fit(eye.size(), most));
    let out = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId()?, &out)?.get()?;
    encoder.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, width as u32, height as u32, 96.0, 96.0, eye.pixels())?;
    let change = encoder.BitmapTransform()?;
    change.SetScaledWidth(w as u32)?;
    change.SetScaledHeight(h as u32)?;
    encoder.FlushAsync()?.get()?;
    let stream: IRandomAccessStream = out.cast()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.get()?;
    let mut data = vec![0; size as usize];
    reader.ReadBytes(&mut data)?;
    Ok(data)
}
