//! Collection of containers plus their stacking order. Pure logic, unit-tested.

use super::model::{Container, ContainerId, Rect};

#[derive(Debug, Default)]
pub struct ContainerManager {
    containers: Vec<Container>,
    /// Stacking order among containers, front-most first.
    z_order: Vec<ContainerId>,
    next_id: ContainerId,
}

impl ContainerManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            ..Self::default()
        }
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
            .apply_grid(GridConfig::new(8, 1, true).unwrap(), 30, 96);
        assert_eq!(m.get(a).unwrap().grid.size().to_string(), "8 × 1");
        assert_eq!(m.get(b).unwrap().grid, GridConfig::default());
        assert_eq!(m.get(b).unwrap().rect, rect_b);
        assert_eq!(
            m.z_order(),
            z_before.as_slice(),
            "GRID never touches Z-order"
        );
        let d = m.duplicate(a, 24).unwrap();
        assert_eq!(m.get(d).unwrap().grid, m.get(a).unwrap().grid);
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
