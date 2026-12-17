//! Cell occupancy of a container's GRID (prepared for V0.3.0 Application
//! Management).
//!
//! Slots are a row-major list: slot `i` is at column `i % columns`, row
//! `i / columns`. A slot holds an item or is deliberately empty. The list is
//! independent of the grid size, so changing columns × rows never deletes an
//! item: slots beyond the visible capacity simply overflow into scrollable
//! rows, and the relative order is preserved.
// TODO(V0.2 UI): remove once the Direct2D GRID picker and renderer use this module.
#![allow(dead_code)]

/// Identifier of an item (shortcut, file, folder…). Items arrive in V0.3.
pub type ItemId = u64;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Slots {
    cells: Vec<Option<ItemId>>,
}

impl Slots {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, index: usize) -> Option<ItemId> {
        self.cells.get(index).copied().flatten()
    }

    /// Number of slots up to and including the last occupied one.
    pub fn used_len(&self) -> usize {
        self.cells.len()
    }

    pub fn item_count(&self) -> usize {
        self.cells.iter().flatten().count()
    }

    /// Items in slot order (empty cells skipped).
    pub fn items(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.cells.iter().flatten().copied()
    }

    pub fn position(&self, item: ItemId) -> Option<usize> {
        self.cells.iter().position(|c| *c == Some(item))
    }

    /// Items stored beyond `capacity` (reachable only by scrolling).
    pub fn overflow(&self, capacity: usize) -> impl Iterator<Item = ItemId> + '_ {
        self.cells.iter().skip(capacity).flatten().copied()
    }

    /// Put `item` in the first empty slot (or after the last one).
    pub fn push(&mut self, item: ItemId) -> usize {
        match self.cells.iter().position(Option::is_none) {
            Some(i) => {
                self.cells[i] = Some(item);
                i
            }
            None => {
                self.cells.push(Some(item));
                self.cells.len() - 1
            }
        }
    }

    /// Put `item` at `index`. If the slot is occupied, the previous occupant
    /// is returned (never dropped silently) so the caller can re-place it.
    pub fn place(&mut self, index: usize, item: ItemId) -> Option<ItemId> {
        if self.cells.len() <= index {
            self.cells.resize(index + 1, None);
        }
        self.cells[index].replace(item)
    }

    /// Insert `item` at `index`, shifting following items one slot further
    /// (the first empty slot after `index` absorbs the shift).
    pub fn insert(&mut self, index: usize, item: ItemId) {
        if self.cells.len() <= index {
            self.cells.resize(index, None);
            self.cells.push(Some(item));
            return;
        }
        if let Some(rel) = self.cells[index..].iter().position(Option::is_none) {
            self.cells.remove(index + rel);
        }
        self.cells.insert(index, Some(item));
        self.trim();
    }

    /// Empty a slot, leaving it deliberately empty. Returns the removed item.
    pub fn take(&mut self, index: usize) -> Option<ItemId> {
        let item = self.cells.get_mut(index)?.take();
        self.trim();
        item
    }

    /// Move the content of `from` to `to`: into an empty cell it moves, onto
    /// an occupied cell the two items are swapped. Returns `false` if `from`
    /// is empty.
    pub fn move_or_swap(&mut self, from: usize, to: usize) -> bool {
        if self.get(from).is_none() {
            return false;
        }
        if from == to {
            return true;
        }
        let max = from.max(to);
        if self.cells.len() <= max {
            self.cells.resize(max + 1, None);
        }
        self.cells.swap(from, to);
        self.trim();
        true
    }

    /// Drop trailing empty cells (they carry no information).
    fn trim(&mut self) {
        while self.cells.last() == Some(&None) {
            self.cells.pop();
        }
    }
}

/// Move an item from one container's slots to another's (drag-and-drop
/// between containers). The target slot's occupant, if any, goes to the
/// source slot (swap), so nothing is lost. Returns `false` if `from` is empty.
pub fn transfer(src: &mut Slots, from: usize, dst: &mut Slots, to: usize) -> bool {
    let Some(item) = src.take(from) else {
        return false;
    };
    if let Some(previous) = dst.place(to, item) {
        src.place(from, previous);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(n: u64) -> Slots {
        let mut s = Slots::new();
        for i in 1..=n {
            s.push(i);
        }
        s
    }

    #[test]
    fn move_to_empty_cell_and_swap() {
        let mut s = filled(3); // [1,2,3]
        assert!(s.move_or_swap(0, 5)); // [_,2,3,_,_,1]
        assert_eq!((s.get(0), s.get(5)), (None, Some(1)));
        assert!(s.move_or_swap(1, 5)); // swap 2 <-> 1
        assert_eq!((s.get(1), s.get(5)), (Some(1), Some(2)));
        assert!(!s.move_or_swap(0, 1), "moving an empty cell is refused");
        assert_eq!(s.item_count(), 3);
    }

    #[test]
    fn deliberately_empty_cells_are_kept() {
        let mut s = Slots::new();
        s.place(4, 7);
        assert_eq!(s.used_len(), 5);
        assert_eq!(s.get(2), None);
        assert_eq!(s.push(8), 0, "push fills the first gap");
        assert_eq!(s.take(4), Some(7));
        assert_eq!(s.used_len(), 1, "trailing empties are trimmed");
    }

    #[test]
    fn place_on_occupied_cell_returns_previous_item() {
        let mut s = filled(2);
        assert_eq!(s.place(0, 9), Some(1));
    }

    #[test]
    fn insert_shifts_until_first_gap() {
        let mut s = Slots::new();
        s.place(0, 1);
        s.place(1, 2);
        s.place(3, 4); // [1,2,_,4]
        s.insert(0, 9); // [9,1,2,4]
        assert_eq!(s.items().collect::<Vec<_>>(), vec![9, 1, 2, 4]);
        assert_eq!(s.used_len(), 4);
    }

    #[test]
    fn shrinking_the_grid_loses_nothing_and_keeps_order() {
        let s = filled(12); // a full 4 × 3 grid
        let small_capacity = 2 * 2;
        let visible: Vec<_> = s.items().take(small_capacity).collect();
        let overflow: Vec<_> = s.overflow(small_capacity).collect();
        assert_eq!(visible, vec![1, 2, 3, 4]);
        assert_eq!(overflow, (5..=12).collect::<Vec<_>>());
        assert_eq!(s.item_count(), 12);
        // Growing back shows everything in the same order.
        assert_eq!(s.overflow(64).count(), 0);
        assert_eq!(s.items().collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
    }

    #[test]
    fn transfer_between_containers() {
        let mut a = filled(3);
        let mut b = Slots::new();
        assert!(transfer(&mut a, 1, &mut b, 0));
        assert_eq!((a.get(1), b.get(0)), (None, Some(2)));
        // Onto an occupied cell: swap, nothing lost.
        assert!(transfer(&mut a, 0, &mut b, 0));
        assert_eq!((a.get(0), b.get(0)), (Some(2), Some(1)));
        assert_eq!(a.item_count() + b.item_count(), 3);
        assert!(!transfer(&mut a, 1, &mut b, 3), "empty source");
    }
}
