//! Collection of containers plus their stacking order. Pure logic, unit-tested.

use super::item::{Item, ItemId};
use super::model::{Container, ContainerId, Rect};

#[derive(Debug, Default)]
pub struct ContainerManager {
    containers: Vec<Container>,
    /// Stacking order among containers, front-most first.
    z_order: Vec<ContainerId>,
    next_id: ContainerId,
    next_item_id: ItemId,
}

impl ContainerManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            next_item_id: 1,
            ..Self::default()
        }
    }

    /// Rebuild from persisted containers, given front-most first.
    pub fn from_containers(front_to_back: Vec<Container>) -> Self {
        let mut m = Self::new();
        for mut c in front_to_back {
            c.repair();
            m.next_id = m.next_id.max(c.id + 1);
            let max_item = c.items.iter().map(|i| i.id).max().unwrap_or(0);
            m.next_item_id = m.next_item_id.max(max_item + 1);
            m.z_order.push(c.id);
            m.containers.push(c);
        }
        m
    }

    /// Containers, front-most first (persistence order).
    pub fn in_z_order(&self) -> Vec<&Container> {
        self.z_order.iter().filter_map(|id| self.get(*id)).collect()
    }

    /// A new, globally unique item id.
    pub fn alloc_item_id(&mut self) -> ItemId {
        let id = self.next_item_id;
        self.next_item_id += 1;
        id
    }

    /// Which container holds this item.
    pub fn owner_of(&self, item: ItemId) -> Option<ContainerId> {
        self.containers
            .iter()
            .find(|c| c.item(item).is_some())
            .map(|c| c.id)
    }

    /// Move `items` to container `dst`, starting at slot `at`.
    ///
    /// * Same container: a single item onto an occupied cell swaps with it,
    ///   onto an empty cell it moves; several items are re-inserted in order.
    /// * Other container: items are removed from their source (cells left
    ///   empty) and inserted at `at`, pushing occupants further. Nothing is lost.
    ///
    /// Returns the number of items moved.
    pub fn move_items(&mut self, items: &[ItemId], dst: ContainerId, at: usize) -> usize {
        if self.get(dst).is_none() {
            return 0;
        }
        if let [single] = items {
            if self.owner_of(*single) == Some(dst) {
                let c = self.get_mut(dst).expect("checked");
                let Some(from) = c.slots.position(*single) else {
                    return 0;
                };
                return usize::from(c.slots.move_or_swap(from, at));
            }
        }
        let mut moving: Vec<Item> = Vec::new();
        for &id in items {
            if let Some(owner) = self.owner_of(id) {
                if let Some(item) = self.get_mut(owner).and_then(|c| c.take_item(id)) {
                    moving.push(item);
                }
            }
        }
        let n = moving.len();
        self.get_mut(dst)
            .expect("checked")
            .add_items(moving, Some(at));
        n
    }

    /// Create a container on top of the others.
    pub fn create(&mut self, title: impl Into<String>, rect: Rect) -> ContainerId {
        let id = self.next_id;
        self.next_id += 1;
        self.containers.push(Container::new(id, title, rect));
        self.z_order.insert(0, id);
        id
    }

    /// Duplicate a container (title, size, states), offset by `offset` pixels,
    /// placed directly in front of the original.
    pub fn duplicate(&mut self, id: ContainerId, offset: i32) -> Option<ContainerId> {
        let source = self.get(id)?.clone();
        let new_id = self.next_id;
        self.next_id += 1;
        let mut copy = source;
        copy.id = new_id;
        copy.rect.x += offset;
        copy.rect.y += offset;
        copy.locked = false;
        // Items are copied as new references with fresh ids.
        let mut slots = super::slots::Slots::new();
        for idx in 0..copy.slots.used_len() {
            if let Some(old) = copy.slots.get(idx) {
                let fresh = self.next_item_id;
                self.next_item_id += 1;
                if let Some(item) = copy.item_mut(old) {
                    item.id = fresh;
                    if let Some(org) = item.organized.take() {
                        item.target = org.stored_path;
                    }
                }
                slots.place(idx, fresh);
            }
        }
        copy.slots = slots;
        self.containers.push(copy);
        let pos = self.z_index(id).unwrap_or(0);
        self.z_order.insert(pos, new_id);
        Some(new_id)
    }

    pub fn remove(&mut self, id: ContainerId) -> Option<Container> {
        let idx = self.containers.iter().position(|c| c.id == id)?;
        self.z_order.retain(|&z| z != id);
        Some(self.containers.remove(idx))
    }

    pub fn get(&self, id: ContainerId) -> Option<&Container> {
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn get_mut(&mut self, id: ContainerId) -> Option<&mut Container> {
        self.containers.iter_mut().find(|c| c.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Container> {
        self.containers.iter()
    }

    /// Ids, front-most first.
    pub fn z_order(&self) -> &[ContainerId] {
        &self.z_order
    }

    pub fn z_index(&self, id: ContainerId) -> Option<usize> {
        self.z_order.iter().position(|&z| z == id)
    }

    /// Returns `true` if the order changed.
    pub fn bring_to_front(&mut self, id: ContainerId) -> bool {
        self.move_to(id, 0)
    }

    pub fn send_to_back(&mut self, id: ContainerId) -> bool {
        let last = self.z_order.len().saturating_sub(1);
        self.move_to(id, last)
    }

    fn move_to(&mut self, id: ContainerId, target: usize) -> bool {
        match self.z_index(id) {
            Some(i) if i != target => {
                self.z_order.remove(i);
                self.z_order.insert(target, id);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Rect {
        Rect::new(0, 0, 100, 100)
    }

    #[test]
    fn create_puts_new_container_in_front() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let b = m.create("b", r());
        assert_eq!(m.z_order(), &[b, a]);
        assert_ne!(a, b);
    }

    #[test]
    fn bring_to_front_and_send_to_back() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let b = m.create("b", r());
        let c = m.create("c", r());
        assert!(m.bring_to_front(a));
        assert_eq!(m.z_order(), &[a, c, b]);
        assert!(!m.bring_to_front(a));
        assert!(m.send_to_back(c));
        assert_eq!(m.z_order(), &[a, b, c]);
    }

    #[test]
    fn remove_cleans_z_order() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let b = m.create("b", r());
        assert!(m.remove(a).is_some());
        assert_eq!(m.z_order(), &[b]);
        assert!(m.remove(a).is_none());
        assert_eq!(m.iter().count(), 1);
    }

    #[test]
    fn grids_are_independent_between_containers() {
        use crate::container::grid::GridConfig;
        let mut m = ContainerManager::new();
        let a = m.create("a", Rect::new(10, 10, 300, 200));
        let b = m.create("b", Rect::new(40, 40, 300, 200));
        let z_before = m.z_order().to_vec();
        let rect_b = m.get(b).unwrap().rect;
        m.get_mut(a)
            .unwrap()
            .apply_grid(GridConfig::new(8, 1, true).unwrap(), 0, 30, 96);
        assert_eq!(m.get(a).unwrap().grid.size().to_string(), "8 × 1");
        assert_eq!(m.get(b).unwrap().grid, GridConfig::default());
        assert_eq!(m.get(b).unwrap().rect, rect_b);
        assert_eq!(
            m.z_order(),
            z_before.as_slice(),
            "GRID never touches Z-order"
        );
        let ids = with_items(&mut m, a, 2);
        let d = m.duplicate(a, 24).unwrap();
        assert_eq!(m.get(d).unwrap().grid, m.get(a).unwrap().grid);
        let copy_ids: Vec<ItemId> = m.get(d).unwrap().slots.items().collect();
        assert_eq!(copy_ids.len(), 2);
        assert!(copy_ids.iter().all(|i| !ids.contains(i)), "fresh ids");
        assert_eq!(m.owner_of(ids[0]), Some(a));
    }

    fn with_items(m: &mut ContainerManager, c: ContainerId, n: usize) -> Vec<ItemId> {
        let items: Vec<Item> = (0..n)
            .map(|_| {
                let id = m.alloc_item_id();
                Item::new(id, format!(r"C:\x\{id}.lnk"), false, None)
            })
            .collect();
        let ids = items.iter().map(|i| i.id).collect();
        m.get_mut(c).unwrap().add_items(items, None);
        ids
    }

    #[test]
    fn move_single_item_within_container_moves_or_swaps() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let ids = with_items(&mut m, a, 3);
        assert_eq!(m.move_items(&[ids[0]], a, 5), 1);
        assert_eq!(m.get(a).unwrap().slots.get(5), Some(ids[0]));
        assert_eq!(m.get(a).unwrap().slots.get(0), None, "empty cell kept");
        assert_eq!(m.move_items(&[ids[1]], a, 5), 1, "swap");
        let s = &m.get(a).unwrap().slots;
        assert_eq!((s.get(1), s.get(5)), (Some(ids[0]), Some(ids[1])));
    }

    #[test]
    fn move_items_between_containers_loses_nothing() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let b = m.create("b", r());
        let ia = with_items(&mut m, a, 3);
        let ib = with_items(&mut m, b, 2);
        assert_eq!(m.move_items(&[ia[0], ia[2]], b, 0), 2);
        assert_eq!(
            m.get(b).unwrap().slots.items().collect::<Vec<_>>(),
            vec![ia[0], ia[2], ib[0], ib[1]]
        );
        assert_eq!(
            m.get(a).unwrap().slots.items().collect::<Vec<_>>(),
            vec![ia[1]]
        );
        assert_eq!(m.owner_of(ia[2]), Some(b));
        let total: usize = m.iter().map(|c| c.items.len()).sum();
        assert_eq!(total, 5);
        assert!(ia.iter().chain(&ib).all(|i| m.owner_of(*i).is_some()));
    }

    #[test]
    fn item_ids_are_unique_and_survive_reload() {
        let mut m = ContainerManager::new();
        let a = m.create("a", r());
        let ids = with_items(&mut m, a, 3);
        let saved: Vec<Container> = m.in_z_order().into_iter().cloned().collect();
        let mut reloaded = ContainerManager::from_containers(saved);
        assert!(reloaded.alloc_item_id() > *ids.iter().max().unwrap());
        assert_eq!(reloaded.create("b", r()), a + 1);
    }

    #[test]
    fn duplicate_is_offset_unlocked_and_in_front_of_source() {
        let mut m = ContainerManager::new();
        let a = m.create("a", Rect::new(10, 10, 100, 100));
        let b = m.create("b", r());
        m.get_mut(a).unwrap().locked = true;
        m.get_mut(a).unwrap().minimize(20);
        let d = m.duplicate(a, 24).unwrap();
        let dup = m.get(d).unwrap();
        assert_eq!(dup.title, "a");
        assert_eq!((dup.rect.x, dup.rect.y), (34, 34));
        assert!(dup.minimized && !dup.locked);
        assert_eq!(dup.expanded_height, 100);
        assert_eq!(m.z_order(), &[b, d, a]);
    }
}
