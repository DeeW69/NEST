//! Native icons of items, extracted off the UI thread and cached.
//!
//! A single worker thread (COM STA) asks the Shell for each icon with
//! `IShellItemImageFactory::GetImage(SIIGBF_ICONONLY)`: applications, custom
//! shortcut icons (`.lnk`), folders, file types and virtual shell items all
//! come from the same API Explorer uses. Results (or failures, so they are
//! not retried in a loop) are cached per (path, pixel size); the UI thread
//! is told with one `WM_APP_ICONS_READY` per batch and re-renders. Items
//! whose icon cannot be obtained get a drawn fallback (see `render::draw`).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::render::surface::IconImage;

/// Upper bound of cached images (a few MB at most).
const MAX_CACHED: usize = 1024;

type Key = (String, u32);

struct Shared {
    cache: Mutex<HashMap<Key, Option<Arc<IconImage>>>>,
    pending: Mutex<HashSet<Key>>,
    notified: AtomicBool,
    notify: isize,
}

pub struct IconStore {
    shared: Arc<Shared>,
    tx: Option<Sender<Key>>,
}

fn key(path: &str, size: u32) -> Key {
    (path.to_lowercase(), size)
}

impl IconStore {
    /// Start the worker; `notify` receives `WM_APP_ICONS_READY`.
    pub fn start(notify: HWND) -> Self {
        let shared = Arc::new(Shared {
            cache: Mutex::new(HashMap::new()),
            pending: Mutex::new(HashSet::new()),
            notified: AtomicBool::new(false),
            notify: notify.0 as isize,
        });
        let (tx, rx) = channel::<Key>();
        let worker_shared = Arc::clone(&shared);
        let spawned = std::thread::Builder::new()
            .name("nest-icons".into())
            .stack_size(256 * 1024)
            .spawn(move || worker(rx, worker_shared));
        let tx = match spawned {
            Ok(_) => Some(tx),
            Err(e) => {
                tracing::error!("icon worker not started ({e}): fallback icons only");
                None
            }
        };
        Self { shared, tx }
    }

    /// Schedule an icon if it is neither cached nor pending.
    pub fn request(&self, path: &str, size: u32) {
        let k = key(path, size);
        if self
            .shared
            .cache
            .lock()
            .map(|c| c.contains_key(&k))
            .unwrap_or(true)
        {
            return;
        }
        let Ok(mut pending) = self.shared.pending.lock() else {
            return;
        };
        if pending.insert(k.clone()) {
            if let Some(tx) = &self.tx {
                let _ = tx.send(k);
            }
        }
    }

    /// Cached icon, or `None` (then it is requested and a fallback is drawn).
    pub fn get(&self, path: &str, size: u32) -> Option<IconImage> {
        let k = key(path, size);
        let cached = self.shared.cache.lock().ok()?.get(&k).cloned();
        match cached {
            Some(image) => image.map(|i| (*i).clone()),
            None => {
                self.request(path, size);
                None
            }
        }
    }

    /// Called on `WM_APP_ICONS_READY`: allow the next notification.
    pub fn collect(&mut self) {
        self.shared.notified.store(false, Ordering::SeqCst);
    }

    /// Forget every icon (e.g. after "refresh icons").
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        if let Ok(mut c) = self.shared.cache.lock() {
            c.clear();
        }
    }
}

fn worker(rx: Receiver<Key>, shared: Arc<Shared>) {
    // STA: the Shell's icon handlers expect an apartment with a message pump;
    // GetImage does not need one for icons.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    while let Ok(first) = rx.recv() {
        let mut batch = vec![first];
        batch.extend(rx.try_iter());
        for (path, size) in batch {
            let image = extract(&path, size);
            if image.is_none() {
                tracing::debug!("no icon for {path:?} at {size}px: fallback");
            }
            if let Ok(mut cache) = shared.cache.lock() {
                if cache.len() >= MAX_CACHED {
                    cache.clear();
                }
                cache.insert((path.clone(), size), image.map(Arc::new));
            }
            if let Ok(mut pending) = shared.pending.lock() {
                pending.remove(&(path, size));
            }
        }
        if !shared.notified.swap(true, Ordering::SeqCst) {
            unsafe {
                let _ = PostMessageW(
                    HWND(shared.notify as *mut _),
                    crate::app::WM_APP_ICONS_READY,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
    if com {
        unsafe { CoUninitialize() };
    }
}

/// Icon of a path or shell parsing name, as premultiplied BGRA.
pub fn extract(path: &str, size: u32) -> Option<IconImage> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let side = size.clamp(16, 256) as i32;
        let hbmp = factory
            .GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
            .ok()?;
        let image = read_bitmap(hbmp);
        let _ = DeleteObject(hbmp);
        image
    }
}

unsafe fn read_bitmap(hbmp: HBITMAP) -> Option<IconImage> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        hbmp,
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut _),
    ) == 0
    {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let dc = CreateCompatibleDC(None);
    let lines = GetDIBits(
        dc,
        hbmp,
        0,
        h as u32,
        Some(bgra.as_mut_ptr().cast()),
        &mut info,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(dc);
    if lines == 0 {
        return None;
    }
    normalize_alpha(&mut bgra);
    Some(IconImage {
        width: w as u32,
        height: h as u32,
        bgra,
    })
}

/// Make pixels premultiplied: icons without alpha become opaque; straight
/// alpha (a colour channel above alpha somewhere) is premultiplied.
pub fn normalize_alpha(bgra: &mut [u8]) {
    let any_alpha = bgra.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    if !any_alpha {
        for p in bgra.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        return;
    }
    let straight = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[0] > p[3] || p[1] > p[3] || p[2] > p[3]);
    if straight {
        for p in bgra.as_chunks_mut::<4>().0 {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_icons_without_alpha_become_visible() {
        let mut px = vec![10, 20, 30, 0, 40, 50, 60, 0];
        normalize_alpha(&mut px);
        assert_eq!(px, vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }

    #[test]
    fn straight_alpha_is_premultiplied_and_premultiplied_is_kept() {
        let mut straight = vec![200, 100, 50, 128, 0, 0, 0, 0];
        normalize_alpha(&mut straight);
        assert_eq!(straight, vec![100, 50, 25, 128, 0, 0, 0, 0]);
        let mut pre = vec![100, 50, 25, 128, 255, 255, 255, 255];
        let copy = pre.clone();
        normalize_alpha(&mut pre);
        assert_eq!(pre, copy);
    }
}
