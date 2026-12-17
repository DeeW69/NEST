//! Native icon extraction and cache (Lot 5).

use windows::Win32::Foundation::HWND;

use crate::render::surface::IconImage;

pub struct IconStore;

impl IconStore {
    pub fn start(_notify: HWND) -> Self {
        Self
    }

    pub fn request(&mut self, _path: &str, _size: u32) {}

    pub fn get(&self, _path: &str, _size: u32) -> Option<IconImage> {
        None
    }

    pub fn collect(&mut self) {}
}
