//! Internal drag of items between cells and containers (Lot 4).

use crate::container::item::ItemId;
use crate::container::model::ContainerId;

use super::{Action, App};

pub struct InternalDrag {
    pub source: ContainerId,
    pub items: Vec<ItemId>,
    pub active: bool,
}

impl App {
    pub(super) fn drag_move(&mut self, _id: ContainerId, _x: i32, _y: i32) -> bool {
        false
    }

    pub(super) fn drag_finish(&mut self, _id: ContainerId, _x: i32, _y: i32) -> Option<Action> {
        None
    }

    pub(super) fn drag_cancel(&mut self) {
        self.drag = None;
    }
}
