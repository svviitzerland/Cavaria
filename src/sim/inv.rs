//! Item stacks, the backpack and the colony's shared Stores.
use super::db::{ItemId, db, item_def};
use serde::{Deserialize, Serialize};

pub const HOTBAR: usize = 10;
pub const SLOTS: usize = 40;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stack {
    pub id: ItemId,
    pub n: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bag(pub Vec<Option<Stack>>);

impl Default for Bag {
    fn default() -> Self {
        Bag(vec![None; SLOTS])
    }
}
impl Bag {
    /// Adds items and returns how many did not fit.
    pub fn add(&mut self, id: ItemId, mut n: u32) -> u32 {
        let max = item_def(id).stack;
        for s in self.0.iter_mut().flatten().filter(|s| s.id == id) {
            let m = n.min(max - s.n.min(max));
            s.n += m;
            n -= m;
        }
        for s in self.0.iter_mut().filter(|s| s.is_none()) {
            if n == 0 {
                break;
            }
            let m = n.min(max);
            *s = Some(Stack { id, n: m });
            n -= m;
        }
        n
    }
    pub fn has_room(&self, id: ItemId) -> bool {
        let max = item_def(id).stack;
        self.0.iter().any(|s| s.is_none_or(|s| s.id == id && s.n < max))
    }
    pub fn count(&self, id: ItemId) -> u32 {
        self.0.iter().flatten().filter(|s| s.id == id).map(|s| s.n).sum()
    }
    /// Removes up to n, returning how many were removed.
    pub fn take(&mut self, id: ItemId, mut n: u32) -> u32 {
        let want = n;
        for s in self.0.iter_mut().rev() {
            if let Some(k) = s
                && k.id == id
            {
                let m = n.min(k.n);
                k.n -= m;
                n -= m;
                if k.n == 0 {
                    *s = None;
                }
            }
        }
        want - n
    }
    pub fn take_slot(&mut self, i: usize, n: u32) {
        if let Some(k) = &mut self.0[i] {
            k.n = k.n.saturating_sub(n);
            if k.n == 0 {
                self.0[i] = None;
            }
        }
    }
}

/// Everything the colony owns in common. Unlimited, by design.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stores(Vec<u32>);

impl Default for Stores {
    fn default() -> Self {
        Stores(vec![0; db().items.len()])
    }
}
impl Stores {
    pub fn get(&self, id: ItemId) -> u32 {
        self.0[id as usize]
    }
    pub fn add(&mut self, id: ItemId, n: u32) {
        self.0[id as usize] += n;
    }
    pub fn take(&mut self, id: ItemId, n: u32) -> u32 {
        let m = n.min(self.0[id as usize]);
        self.0[id as usize] -= m;
        m
    }
    pub fn iter(&self) -> impl Iterator<Item = (ItemId, u32)> + '_ {
        self.0.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| (i as ItemId, *n))
    }
    pub fn fit(&mut self) {
        self.0.resize(db().items.len(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::item;
    #[test]
    fn bag_stacks_and_takes() {
        let mut b = Bag::default();
        assert_eq!(b.add(item::DIRT, 1500), 0);
        assert_eq!(b.count(item::DIRT), 1500);
        assert_eq!(b.0.iter().flatten().count(), 2);
        assert_eq!(b.take(item::DIRT, 1200), 1200);
        assert_eq!(b.count(item::DIRT), 300);
        for _ in 0..SLOTS {
            b.add(item::PICK_FLINT, 1);
        }
        assert_eq!(b.add(item::CLUB, 1), 1);
        assert!(!b.has_room(item::CLUB) && b.has_room(item::DIRT));
    }
}
