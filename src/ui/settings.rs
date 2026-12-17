//! Per-container settings panel (Lot 2).

use crate::container::model::ContainerId;

pub fn open(id: ContainerId) {
    crate::app::perform(crate::app::Action::ContainerMenu(id, None));
}

pub fn close_all() {}
