//! Feasibility probe (LOT 1, option "hosted shell view"): host the Windows
//! folder view (`IExplorerBrowser`) in a window of our own, hide items with a
//! documented `IFolderFilter`, try a wallpaper behind the icons
//! (`IVisualProperties::SetWatermark`) and capture the result.
//!
//! Usage: `eb_probe <folder> <out.bmp> <watermark: none|default|alpha> [hide-name…]`
//! Prints the items the view shows, then exits. Touches no file.

use std::cell::Cell;

use windows::core::{implement, w, Error, Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, S_FALSE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[implement(IFolderFilter)]
struct Filter {
    hide: Vec<String>,
    calls: Cell<u32>,
}

impl IFolderFilter_Impl for Filter_Impl {
    fn ShouldShow(
        &self,
        psf: Option<&IShellFolder>,
        _folder: *const ITEMIDLIST,
        item: *const ITEMIDLIST,
    ) -> windows::core::Result<()> {
        self.calls.set(self.calls.get() + 1);
        let Some(psf) = psf else { return Ok(()) };
        let name = unsafe {
            let mut sr = STRRET::default();
            if psf
                .GetDisplayNameOf(item, SHGDNF(SHGDN_INFOLDER.0 | SHGDN_FORPARSING.0), &mut sr)
                .is_err()
            {
                return Ok(());
            }
            let mut p = PWSTR::null();
            if StrRetToStrW(&mut sr, Some(item), &mut p).is_err() {
                return Ok(());
            }
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        };
        if self.hide.iter().any(|h| h.eq_ignore_ascii_case(&name)) {
            Err(Error::from(S_FALSE)) // S_FALSE: do not show
        } else {
            Ok(())
        }
    }

    fn GetEnumFlags(
        &self,
        _psf: Option<&IShellFolder>,
        _folder: *const ITEMIDLIST,
        _hwnd: *mut HWND,
        _flags: *mut u32,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

fn pump(ms: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    unsafe {
        let mut msg = MSG::default();
        while std::time::Instant::now() < end {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
}

/// A colourful bitmap standing in for the wallpaper.
unsafe fn gradient(w: i32, h: i32) -> HBITMAP {
    let bi = BITMAPINFO {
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
    let mut bits = std::ptr::null_mut();
    let bmp = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = (x * 255 / w) as u32;
            let g = 40u32;
            let b = (y * 255 / h) as u32;
            px[(y * w + x) as usize] = 0xFF00_0000 | (r << 16) | (g << 8) | b;
        }
    }
    bmp
}

unsafe fn capture(hwnd: HWND, w: i32, h: i32, out: &str) {
    let screen = GetDC(None);
    let mem = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, h);
    let old = SelectObject(mem, bmp);
    let _ = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(2));
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut data = vec![0u8; (w * h * 4) as usize];
    GetDIBits(
        mem,
        bmp,
        0,
        h as u32,
        Some(data.as_mut_ptr() as _),
        &mut bi,
        DIB_RGB_COLORS,
    );
    SelectObject(mem, old);
    let _ = DeleteObject(bmp);
    let _ = DeleteDC(mem);
    ReleaseDC(None, screen);
    let mut f = Vec::new();
    let size = 54 + data.len() as u32;
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&size.to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&w.to_le_bytes());
    f.extend_from_slice(&h.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0u8; 24]);
    f.extend_from_slice(&data);
    std::fs::write(out, f).unwrap();
}

fn main() -> windows::core::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: eb_probe <folder> <out.bmp> <none|default|alpha> [hide…]");
        std::process::exit(2);
    }
    let (folder, out, wm) = (&args[1], &args[2], args[3].as_str());
    let hide: Vec<String> = args[4..].to_vec();
    unsafe {
        OleInitialize(None)?;
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: w!("NEST.EbProbe"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let (w, h) = (900, 560);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("NEST.EbProbe"),
            w!("eb_probe"),
            WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN,
            40,
            40,
            w,
            h,
            None,
            None,
            inst,
            None,
        )?;
        let eb: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER)?;
        let rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let fs = FOLDERSETTINGS {
            ViewMode: FVM_ICON.0 as u32,
            fFlags: (FWF_NOCOLUMNHEADER.0 | FWF_NOHEADERINALLVIEWS.0 | FWF_NOSCROLL.0) as u32,
        };
        eb.Initialize(hwnd, &rc, Some(&fs))?;
        eb.SetOptions(EBO_NOBORDER | EBO_NOTRAVELLOG | EBO_NOPERSISTVIEWSTATE)?;
        let filter: IFolderFilter = Filter {
            hide: hide.clone(),
            calls: Cell::new(0),
        }
        .into();
        match eb.cast::<IFolderFilterSite>() {
            Ok(site) => println!("IFolderFilterSite: {:?}", site.SetFilter(&filter)),
            Err(e) => println!("IFolderFilterSite: unavailable ({e})"),
        }
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(folder.as_str()), None, &mut pidl, 0, None)?;
        eb.BrowseToIDList(pidl, SBSP_ABSOLUTE)?;
        ILFree(Some(pidl));
        pump(1500);
        let view: IFolderView2 = eb.GetCurrentView()?;
        if let Ok(vp) = view.cast::<IVisualProperties>() {
            println!("IVisualProperties: available");
            println!(
                "  text colour: {:?}",
                vp.SetColor(VPCF_TEXT, COLORREF(0x00FF_FFFF))
            );
            if wm != "none" {
                let flags = if wm == "alpha" {
                    VPWF_ALPHABLEND
                } else {
                    VPWF_DEFAULT
                };
                println!("  watermark: {:?}", vp.SetWatermark(gradient(w, h), flags));
            }
        } else {
            println!("IVisualProperties: unavailable");
        }
        pump(1200);
        let items: IShellItemArray = view.Items(SVGIO_ALLVIEW)?;
        let n = items.GetCount()?;
        println!("items shown: {n}");
        for i in 0..n {
            let it = items.GetItemAt(i)?;
            let name = it.GetDisplayName(SIGDN_NORMALDISPLAY)?;
            println!("  - {}", name.to_string().unwrap_or_default());
            CoTaskMemFree(Some(name.0 as *const _));
        }
        capture(hwnd, w, h, out);
        let _ = eb.Destroy();
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}
