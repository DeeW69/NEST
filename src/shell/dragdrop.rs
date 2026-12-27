//! OLE drag-and-drop target of the containers.
//!
//! Accepts drags from the desktop, rs-desktop (rust-explorer), Explorer and
//! any application offering shell items. Data is read in this order:
//! 1. `SHCreateShellItemArrayFromDataObject` — understands "Shell IDList
//!    Array" (PIDLs), which is what shell views such as rs-desktop provide
//!    (`SHDoDragDrop` + PIDLs; CF_HDROP is not guaranteed there);
//! 2. `CF_HDROP` (`DragQueryFileW`) as a fallback.
//!
//! Every format offered is logged at the first DragEnter of each drag, to
//! analyse what a source really exposes (`nest.log`).
//!
//! NEST stores references: the drop effect returned is LINK (or COPY when the
//! source does not allow LINK), never MOVE, so the source never moves nor
//! deletes the original.

use std::cell::RefCell;

use windows::core::{implement, Result, PWSTR};
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{
    CoTaskMemFree, IDataObject, DATADIR_GET, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::GetClipboardFormatNameW;
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{
    MODIFIERKEYS_FLAGS, SFGAO_FILESYSTEM, SFGAO_FOLDER, SFGAO_STREAM,
};
use windows::Win32::UI::Shell::{
    DragQueryFileW, IShellItem, IShellItemArray, SHCreateShellItemArrayFromDataObject, HDROP,
    SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};

use crate::app::drag;
use crate::container::model::ContainerId;

/// An element dropped or picked: path or shell parsing name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedItem {
    pub target: String,
    pub is_dir: bool,
    pub name: Option<String>,
}

/// Initialise OLE (STA) on the UI thread: drag-and-drop and shell dialogs.
pub fn init() {
    if let Err(e) = unsafe { OleInitialize(None) } {
        tracing::error!("OleInitialize failed ({e}): drag-and-drop disabled");
    }
}

pub fn register(hwnd: HWND, id: ContainerId) {
    let target: IDropTarget = DropTarget {
        id,
        state: RefCell::new(DragState::default()),
    }
    .into();
    if let Err(e) = unsafe { RegisterDragDrop(hwnd, &target) } {
        tracing::warn!("RegisterDragDrop failed for container {id}: {e}");
    }
}

pub fn revoke(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

#[derive(Default)]
struct DragState {
    items: Vec<DroppedItem>,
}

#[implement(IDropTarget)]
struct DropTarget {
    id: ContainerId,
    state: RefCell<DragState>,
}

/// LINK if allowed, else COPY, else nothing. Never MOVE.
fn choose_effect(allowed: DROPEFFECT) -> DROPEFFECT {
    if allowed.0 & DROPEFFECT_LINK.0 != 0 {
        DROPEFFECT_LINK
    } else if allowed.0 & DROPEFFECT_COPY.0 != 0 {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

impl DropTarget {
    fn effect(&self, allowed: DROPEFFECT) -> DROPEFFECT {
        if self.state.borrow().items.is_empty() {
            DROPEFFECT_NONE
        } else {
            choose_effect(allowed)
        }
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Option<&IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let items = data.map(read_items).unwrap_or_default();
        let allowed = unsafe { effect.as_ref().copied().unwrap_or_default() };
        note_point(self.id, pt);
        tracing::info!(
            "drag enter on container {} at ({}, {}): {} item(s), allowed effects {:#x}, formats [{}]",
            self.id,
            pt.x,
            pt.y,
            items.len(),
            allowed.0,
            data.map(|d| formats(d).join(", ")).unwrap_or_default()
        );
        self.state.borrow_mut().items = items;
        let chosen = self.effect(allowed);
        if allowed.0 != 0 && chosen == DROPEFFECT_NONE && !self.state.borrow().items.is_empty() {
            tracing::warn!(
                "drag refused: the source only allows MOVE (NEST never moves originals)"
            );
        }
        unsafe {
            if let Some(e) = effect.as_mut() {
                *e = chosen;
            }
        }
        drag::drop_over(self.id, pt.x, pt.y, chosen != DROPEFFECT_NONE);
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let allowed = unsafe { effect.as_ref().copied().unwrap_or_default() };
        let chosen = self.effect(allowed);
        note_point(self.id, pt);
        unsafe {
            if let Some(e) = effect.as_mut() {
                *e = chosen;
            }
        }
        drag::drop_over(self.id, pt.x, pt.y, chosen != DROPEFFECT_NONE);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        tracing::debug!("drag leaves container {}", self.id);
        self.state.borrow_mut().items.clear();
        drag::drop_leave(self.id);
        Ok(())
    }

    fn Drop(
        &self,
        data: Option<&IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        // Some sources only render their data at drop time: read it again.
        let mut items = data.map(read_items).unwrap_or_default();
        if items.is_empty() {
            items = std::mem::take(&mut self.state.borrow_mut().items);
        }
        self.state.borrow_mut().items.clear();
        let allowed = unsafe { effect.as_ref().copied().unwrap_or_default() };
        note_point(self.id, pt);
        // A2: a drag of desktop icons whose pointer was moved by something
        // else is refused here too (nothing added, the icons stay free).
        let conflict = crate::desktop::engine::self_dragging()
            .then(crate::desktop::engine::drag_conflict)
            .flatten();
        let chosen = if items.is_empty() || conflict.is_some() {
            DROPEFFECT_NONE
        } else {
            choose_effect(allowed)
        };
        let slot = drag::drop_slot(self.id, pt.x, pt.y);
        drag::drop_leave(self.id);
        if let Some(why) = &conflict {
            tracing::warn!(
                "drop on container {} at ({}, {}) refused: {why}",
                self.id,
                pt.x,
                pt.y
            );
            crate::desktop::engine::set_drag_outcome(format!(
                "refused by container {}: {why}",
                self.id
            ));
        } else if chosen != DROPEFFECT_NONE {
            let n = crate::app::add_paths(self.id, slot, items);
            tracing::info!(
                "drop on container {} at ({}, {}): {n} item(s) added at {slot:?}",
                self.id,
                pt.x,
                pt.y
            );
            crate::desktop::engine::set_drag_outcome(format!(
                "added to container {} ({n} item(s))",
                self.id
            ));
        } else {
            tracing::info!("drop on container {} refused (nothing usable)", self.id);
        }
        unsafe {
            if let Some(e) = effect.as_mut() {
                *e = chosen;
            }
        }
        Ok(())
    }
}

/// Record the pointer for the drag check of a drag from the NEST layer.
fn note_point(id: ContainerId, pt: &POINTL) {
    if crate::desktop::engine::self_dragging() {
        crate::desktop::engine::note_drag_point(
            crate::desktop::dragcheck::Target::Container(id),
            pt.x,
            pt.y,
        );
    }
}

// --- reading data objects --------------------------------------------------------

/// Items of a data object (shell items first, CF_HDROP as fallback).
pub fn read_items(data: &IDataObject) -> Vec<DroppedItem> {
    let from_shell: Vec<DroppedItem> =
        unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) }
            .map(|array| items_of_array(&array))
            .unwrap_or_default();
    if !from_shell.is_empty() {
        return from_shell;
    }
    read_hdrop(data)
}

pub fn items_of_array(array: &IShellItemArray) -> Vec<DroppedItem> {
    let n = unsafe { array.GetCount() }.unwrap_or(0);
    (0..n)
        .filter_map(|i| unsafe { array.GetItemAt(i) }.ok())
        .filter_map(|item| item_of_shell_item(&item))
        .collect()
}

fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    unsafe {
        let p: PWSTR = item.GetDisplayName(kind).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty())
    }
}

/// File-system path when there is one, else the shell parsing name
/// (e.g. `::{20D04FE0-…}` for "This PC").
pub fn item_of_shell_item(item: &IShellItem) -> Option<DroppedItem> {
    let attrs = unsafe { item.GetAttributes(SFGAO_FOLDER | SFGAO_FILESYSTEM | SFGAO_STREAM) }
        .map(|a| a.0)
        .unwrap_or(0);
    if let Some(path) = display_name(item, SIGDN_FILESYSPATH) {
        let is_dir = std::path::Path::new(&path).is_dir();
        return Some(DroppedItem {
            target: path,
            is_dir,
            name: None,
        });
    }
    let target = display_name(item, SIGDN_DESKTOPABSOLUTEPARSING)?;
    // A folder-like shell item that is not a file stream (zip files are both).
    let is_dir = attrs & SFGAO_FOLDER.0 != 0 && attrs & SFGAO_STREAM.0 == 0;
    Some(DroppedItem {
        target,
        is_dir,
        name: display_name(item, SIGDN_NORMALDISPLAY),
    })
}

fn read_hdrop(data: &IDataObject) -> Vec<DroppedItem> {
    let fmt = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut out = Vec::new();
    unsafe {
        let Ok(mut medium) = data.GetData(&fmt) else {
            return out;
        };
        let hdrop = HDROP(medium.u.hGlobal.0);
        let n = DragQueryFileW(hdrop, u32::MAX, None);
        for i in 0..n {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            let got = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
            let path = String::from_utf16_lossy(&buf[..got]);
            if !path.is_empty() {
                let is_dir = std::path::Path::new(&path).is_dir();
                out.push(DroppedItem {
                    target: path,
                    is_dir,
                    name: None,
                });
            }
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}

/// Names of every format a data object offers (for the log).
pub fn formats(data: &IDataObject) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(e) = (unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }) else {
        return out;
    };
    loop {
        let mut f = [FORMATETC::default()];
        let mut fetched = 0u32;
        let hr = unsafe { e.Next(&mut f, Some(&mut fetched)) };
        if hr.is_err() || fetched == 0 || hr.0 != 0 {
            break;
        }
        out.push(format!(
            "{} (tymed {:#x})",
            format_name(f[0].cfFormat),
            f[0].tymed
        ));
        if !f[0].ptd.is_null() {
            unsafe { CoTaskMemFree(Some(f[0].ptd as *const _)) };
        }
        if out.len() > 64 {
            break;
        }
    }
    out
}

fn format_name(cf: u16) -> String {
    let standard = match cf {
        1 => Some("CF_TEXT"),
        2 => Some("CF_BITMAP"),
        7 => Some("CF_OEMTEXT"),
        8 => Some("CF_DIB"),
        13 => Some("CF_UNICODETEXT"),
        15 => Some("CF_HDROP"),
        16 => Some("CF_LOCALE"),
        17 => Some("CF_DIBV5"),
        _ => None,
    };
    if let Some(s) = standard {
        return s.to_string();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClipboardFormatNameW(u32::from(cf), &mut buf) };
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        format!("#{cf}")
    }
}

// --- automation ----------------------------------------------------------------------

/// Run the real drop-target code on a shell data object built for `paths`
/// (as Explorer would provide it), at slot `slot` of container `id`.
/// Used by tests instead of moving the user's mouse.
pub fn simulate_drop(
    id: ContainerId,
    paths: &[String],
    at: (i32, i32),
) -> std::result::Result<String, String> {
    use windows::Win32::System::Com::{CoTaskMemFree as Free, IBindCtx};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        BHID_DataObject, SHCreateShellItemArrayFromIDLists, SHParseDisplayName,
    };
    let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
    for p in paths {
        let mut pidl = std::ptr::null_mut();
        unsafe {
            SHParseDisplayName(
                &windows::core::HSTRING::from(p.as_str()),
                None::<&IBindCtx>,
                &mut pidl,
                0,
                None,
            )
        }
        .map_err(|e| format!("{p}: {e}"))?;
        pidls.push(pidl);
    }
    let result = (|| -> Result<String> {
        let consts: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const _).collect();
        let array = unsafe { SHCreateShellItemArrayFromIDLists(&consts)? };
        let data: IDataObject = unsafe { array.BindToHandler(None, &BHID_DataObject)? };
        let target: IDropTarget = DropTarget {
            id,
            state: RefCell::new(DragState::default()),
        }
        .into();
        let pt = POINTL { x: at.0, y: at.1 };
        let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 | 2);
        let mut effect = all;
        unsafe {
            target.DragEnter(&data, MODIFIERKEYS_FLAGS(1), pt, &mut effect)?;
            let enter = effect;
            effect = all;
            target.DragOver(MODIFIERKEYS_FLAGS(1), pt, &mut effect)?;
            effect = all;
            target.Drop(&data, MODIFIERKEYS_FLAGS(1), pt, &mut effect)?;
            Ok(format!(
                "enter effect {:#x}, drop effect {:#x}, formats [{}]",
                enter.0,
                effect.0,
                formats(&data).join(", ")
            ))
        }
    })();
    for p in pidls {
        unsafe { Free(Some(p as *const _)) };
    }
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::DROPEFFECT_MOVE;

    #[test]
    fn drop_effect_is_never_move() {
        let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
        assert_eq!(choose_effect(all), DROPEFFECT_LINK);
        assert_eq!(
            choose_effect(DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0)),
            DROPEFFECT_COPY
        );
        // A source that only allows MOVE is refused: the original stays put.
        assert_eq!(choose_effect(DROPEFFECT_MOVE), DROPEFFECT_NONE);
        assert_eq!(choose_effect(DROPEFFECT_NONE), DROPEFFECT_NONE);
    }

    #[test]
    fn standard_format_names() {
        assert_eq!(format_name(15), "CF_HDROP");
        assert_eq!(format_name(13), "CF_UNICODETEXT");
    }
}
