//! Files that somebody drops on the island: turned into something else, or kept on the shelf. Windows itself does the work, so nothing leaves the computer.
use crate::config::{folder, note};
use crate::words::l;
use crate::{lock, news, shell, KAVRA};
use kavra_core::choices::{album, free, kind, Target};
use std::path::{Path, PathBuf};
use windows::core::{Interface, Result, HSTRING};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{BHID_DataObject, ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHOpenFolderAndSelectItems, SHParseDisplayName};

/// What was dropped, and what has become of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hole {
    pub files: Vec<PathBuf>,
    pub working: bool,
    pub made: Vec<PathBuf>,
    pub trouble: Option<String>,
}

pub fn drop_in(files: Vec<PathBuf>) {
    if files.is_empty() || lock(&KAVRA.hole).as_ref().is_some_and(|hole| hole.working) {
        return;
    }
    *lock(&KAVRA.hole) = Some(Hole { files, ..Default::default() });
    news();
}

pub fn make(target: Target) {
    let Some(files) = lock(&KAVRA.hole).as_mut().filter(|hole| !hole.working).map(|hole| {
        hole.working = true;
        hole.files.clone()
    }) else {
        return;
    };
    news();
    std::thread::spawn(move || {
        shell::free();
        let (mut made, mut trouble) = (Vec::new(), None);
        match run(&files, target, &mut made) {
            Ok(()) if made.is_empty() => trouble = Some(l("I found no text in it.", "İçinde yazı bulamadım.").to_string()),
            Ok(()) => {}
            Err(problem) => {
                note(&format!("convert: {problem}"));
                trouble = Some(l("That did not work. The file may be broken, locked, or of a kind that Windows cannot read.", "Olmadı. Dosya bozuk ya da kilitli olabilir, ya da Windows bu türü açamıyordur.").to_string());
            }
        }
        *lock(&KAVRA.hole) = Some(Hole { files, working: false, made, trouble });
        news();
    });
}

fn run(files: &[PathBuf], target: Target, made: &mut Vec<PathBuf>) -> std::result::Result<(), String> {
    let wrong = |problem: windows::core::Error| problem.to_string();
    if target == Target::Pdf {
        let pages: Result<Vec<_>> = files.iter().map(|file| open(file).and_then(|stream| encode(&stream, false, 3200))).collect();
        return keep(&files[0], "pdf", &album(&pages.map_err(wrong)?), made);
    }
    for file in files {
        match target {
            Target::Jpg | Target::Png => {
                let png = target == Target::Png;
                let (data, _, _) = encode(&open(file).map_err(wrong)?, png, u32::MAX).map_err(wrong)?;
                keep(file, if png { "png" } else { "jpg" }, &data, made)?;
            }
            Target::Pictures => {
                let name = stem(file);
                let folder = free(parent(file), &name, "");
                std::fs::create_dir_all(&folder).map_err(|problem| problem.to_string())?;
                let pages = pages(file, 2.0).map_err(wrong)?;
                let wide = pages.len().to_string().len();
                for (at, page) in pages.iter().enumerate() {
                    let data = bytes(page).map_err(wrong)?;
                    std::fs::write(folder.join(format!("{name} {:0wide$}.png", at + 1)), data).map_err(|problem| problem.to_string())?;
                }
                made.push(folder);
            }
            _ => {
                let streams = if kind(file) == "pdf" { pages(file, 2.0) } else { open(file).map(|stream| vec![stream]) }.map_err(wrong)?;
                let texts: Result<Vec<String>> = streams.iter().map(words).collect();
                let text = texts.map_err(wrong)?.join("\r\n\r\n").trim().to_string();
                if !text.is_empty() {
                    keep(file, "txt", format!("\u{feff}{text}\r\n").as_bytes(), made)?;
                }
            }
        }
    }
    Ok(())
}

fn parent(file: &Path) -> &Path {
    file.parent().unwrap_or(Path::new("."))
}

fn stem(file: &Path) -> String {
    file.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or("Kavra".into())
}

/// Next to the original, under a name that is free.
fn keep(file: &Path, end: &str, data: &[u8], made: &mut Vec<PathBuf>) -> std::result::Result<(), String> {
    let path = free(parent(file), &stem(file), end);
    std::fs::write(&path, data).map_err(|problem| problem.to_string())?;
    made.push(path);
    Ok(())
}

fn open(file: &Path) -> Result<IRandomAccessStream> {
    // Windows wants the path with its own slashes here.
    let path = file.to_string_lossy().replace('/', "\\");
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?.OpenAsync(FileAccessMode::Read)?.get()
}

fn bytes(stream: &IRandomAccessStream) -> Result<Vec<u8>> {
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.get()?;
    let mut data = vec![0; size as usize];
    reader.ReadBytes(&mut data)?;
    Ok(data)
}

/// The size a picture should have, so that no side is longer than this.
fn fit(decoder: &BitmapDecoder, most: u32) -> Result<BitmapTransform> {
    let (width, height) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
    let share = (f64::from(most) / f64::from(width.max(height).max(1))).min(1.0);
    let change = BitmapTransform::new()?;
    if share < 1.0 {
        change.SetScaledWidth(((f64::from(width) * share) as u32).max(1))?;
        change.SetScaledHeight(((f64::from(height) * share) as u32).max(1))?;
        change.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    }
    Ok(change)
}

/// A picture as PNG or JPEG, upright and with its size.
fn encode(stream: &IRandomAccessStream, png: bool, most: u32) -> Result<(Vec<u8>, u32, u32)> {
    let decoder = BitmapDecoder::CreateAsync(stream)?.get()?;
    let change = fit(&decoder, most)?;
    let alpha = if png { BitmapAlphaMode::Straight } else { BitmapAlphaMode::Premultiplied };
    let mut pixels = decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, alpha, &change, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::ColorManageToSRgb)?.get()?.DetachPixelData()?.to_vec();
    if !png {
        // A JPEG has nothing to see through, so white comes behind it.
        for pixel in pixels.chunks_exact_mut(4) {
            let rest = 255 - pixel[3];
            pixel[..3].iter_mut().for_each(|part| *part = part.saturating_add(rest));
            pixel[3] = 255;
        }
    }
    let (mut width, mut height) = (decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?);
    if change.ScaledWidth()? > 0 {
        let turned = width != decoder.PixelWidth()?;
        (width, height) = if turned { (change.ScaledHeight()?, change.ScaledWidth()?) } else { (change.ScaledWidth()?, change.ScaledHeight()?) };
    }
    let out = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(if png { BitmapEncoder::PngEncoderId()? } else { BitmapEncoder::JpegEncoderId()? }, &out)?.get()?;
    encoder.SetPixelData(BitmapPixelFormat::Bgra8, if png { BitmapAlphaMode::Straight } else { BitmapAlphaMode::Ignore }, width, height, 96.0, 96.0, &pixels)?;
    encoder.FlushAsync()?.get()?;
    Ok((bytes(&out.cast()?)?, width, height))
}

/// Every page of a PDF as a picture.
fn pages(file: &Path, scale: f64) -> Result<Vec<IRandomAccessStream>> {
    let path = file.to_string_lossy().replace('/', "\\");
    let document = PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?)?.get()?;
    let mut all = Vec::new();
    for at in 0..document.PageCount()?.min(500) {
        let page = document.GetPage(at)?;
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth((f64::from(page.Size()?.Width) * scale) as u32)?;
        let out = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&out, &options)?.get()?;
        all.push(out.cast()?);
    }
    Ok(all)
}

/// The words in a picture, in the languages that Windows has.
fn words(stream: &IRandomAccessStream) -> Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let decoder = BitmapDecoder::CreateAsync(stream)?.get()?;
    let change = fit(&decoder, OcrEngine::MaxImageDimension()?)?;
    let bitmap = decoder.GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &change, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?.get()?;
    let lines = engine.RecognizeAsync(&bitmap)?.get()?.Lines()?;
    let mut text = Vec::new();
    for line in lines {
        text.push(line.Text()?.to_string_lossy());
    }
    Ok(text.join("\r\n"))
}

// ---- the shelf

fn list() -> PathBuf {
    folder().join("shelf.json")
}

pub fn load() {
    let files: Vec<PathBuf> = std::fs::read(list()).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
    *lock(&KAVRA.shelf) = files.into_iter().filter(|file| file.exists()).collect();
}

pub fn change(act: impl FnOnce(&mut Vec<PathBuf>)) {
    {
        let mut shelf = lock(&KAVRA.shelf);
        act(&mut shelf);
        let _ = std::fs::write(list(), serde_json::to_vec(&*shelf).unwrap_or_default());
    }
    news();
}

pub fn put(files: Vec<PathBuf>) {
    change(|shelf| {
        shelf.retain(|old| !files.contains(old) && old.exists());
        shelf.extend(files);
    });
}

struct Item(*mut ITEMIDLIST);

impl Item {
    fn new(file: &Path) -> Option<Item> {
        let mut item = std::ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(file.as_os_str()), None, &mut item, 0, None) }.ok()?;
        Some(Item(item))
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}

/// Lets the person carry files from the shelf into any other program. Says whether they arrived.
pub fn carry(window: HWND, files: &[PathBuf]) -> bool {
    let items: Vec<Item> = files.iter().filter_map(|file| Item::new(file)).collect();
    let ids: Vec<*const ITEMIDLIST> = items.iter().map(|item| item.0 as *const _).collect();
    if ids.is_empty() {
        return false;
    }
    let act = || unsafe {
        let data: IDataObject = SHCreateShellItemArrayFromIDLists(&ids)?.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(Some(window), &data, None, DROPEFFECT_COPY)
    };
    act().map_err(|problem| note(&format!("drag: {problem}"))).is_ok_and(|effect| effect != DROPEFFECT_NONE)
}

/// Opens the folder with this file chosen in it.
pub fn show(file: &Path) {
    if let Some(item) = Item::new(file) {
        let _ = unsafe { SHOpenFolderAndSelectItems(item.0, None, 0) };
    }
}
