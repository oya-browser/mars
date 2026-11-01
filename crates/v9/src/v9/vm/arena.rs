/**
 * A map from heap identities to values held in one contiguous slab. A lookup is two array reads:
 * a page of slot numbers (for ids below `INTRINSIC_BASE`) and the slot itself. Freed slots go on a
 * free list and are reused, so the slab never holds more than the peak live count. Identities are
 * never reused, so a stale identity finds no slot and is detected as absent. Cloning is a deep
 * copy: a snapshot costs what it copies, and nothing else pays for sharing.
 */
use super::heap::{FastMap, INTRINSIC_BASE};

/** Identities a slot page covers: 2^PAGE_BITS consecutive ids share one page of slot numbers. */
const PAGE_BITS: u32 = 10;
/** Ids per page. */
const PAGE_IDS: usize = 1 << PAGE_BITS;
/** Mask selecting an id's offset inside its page. */
const PAGE_MASK: u32 = PAGE_IDS as u32 - 1;
/** Marks a page entry that holds no slot. */
const NO_SLOT: u32 = u32::MAX;

/** Slot numbers for one run of consecutive identities, and how many of them are held. */
#[derive(Clone)]
struct Page {
    /** The slot of each identity in the page, or `NO_SLOT`. */
    slots: Box<[u32; PAGE_IDS]>,
    /** Identities held; a page that empties is released, so dead ranges do not accumulate. */
    held: u32,
}

impl Page {
    /** An empty page. */
    fn new() -> Self {
        Self {
            slots: Box::new([NO_SLOT; PAGE_IDS]),
            held: 0,
        }
    }
}

/** The slab: pages of slot numbers for dense identities, a hash for the sparse ones (materialized
intrinsics live at `INTRINSIC_BASE` and above), and the entries in slot order. */
#[derive(Clone)]
pub(in crate::v9) struct Arena<V> {
    /** Slot pages for identities below `INTRINSIC_BASE`, indexed by `id >> PAGE_BITS`. */
    pages: Vec<Option<Page>>,
    /** Slots of the identities at or above `INTRINSIC_BASE`. */
    sparse: FastMap<u32, u32>,
    /** Entries in slot order, with holes where a slot is free. */
    entries: Vec<Option<(u32, V)>>,
    /** Freed slots, reused before the slab grows. */
    free: Vec<u32>,
    /** Entries held. */
    len: usize,
}

impl<V> Default for Arena<V> {
    /** An empty slab. */
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            sparse: FastMap::default(),
            entries: Vec::new(),
            free: Vec::new(),
            len: 0,
        }
    }
}

impl<V: std::fmt::Debug> std::fmt::Debug for Arena<V> {
    /** The entries, as a map. */
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<V> Arena<V> {
    /** Entries held. */
    pub fn len(&self) -> usize {
        self.len
    }
    /** Whether `id` is held. */
    pub fn contains_key(&self, id: &u32) -> bool {
        self.position(*id).is_some()
    }
    /** The slot holding `id`, if any: one page read for dense ids, one hash probe for sparse ones. */
    #[inline]
    fn position(&self, id: u32) -> Option<usize> {
        if id >= INTRINSIC_BASE {
            return self.sparse.get(&id).map(|slot| *slot as usize);
        }
        let page = self.pages.get((id >> PAGE_BITS) as usize)?.as_ref()?;
        let slot = page.slots[(id & PAGE_MASK) as usize];
        (slot != NO_SLOT).then_some(slot as usize)
    }
    /** The value held under `id`. */
    #[inline]
    pub fn get(&self, id: &u32) -> Option<&V> {
        let slot = self.position(*id)?;
        self.entries[slot].as_ref().map(|(_, value)| value)
    }
    /** The value held under `id`, for in-place writes. */
    #[inline]
    pub fn get_mut(&mut self, id: &u32) -> Option<&mut V> {
        let slot = self.position(*id)?;
        self.entries[slot].as_mut().map(|(_, value)| value)
    }
    /** Store a value under `id`, returning the one it replaces. */
    pub fn insert(&mut self, id: u32, value: V) -> Option<V> {
        if let Some(slot) = self.position(id) {
            let entry = self.entries[slot].as_mut()?;
            return Some(std::mem::replace(&mut entry.1, value));
        }
        let slot = self.claim_slot();
        self.entries[slot] = Some((id, value));
        self.link(id, slot as u32);
        self.len += 1;
        None
    }
    /** A free slot: a reused one when the free list has any, else a new one at the end. */
    fn claim_slot(&mut self) -> usize {
        match self.free.pop() {
            Some(slot) => slot as usize,
            None => {
                self.entries.push(None);
                self.entries.len() - 1
            }
        }
    }
    /** Record that `id` lives in `slot`. */
    fn link(&mut self, id: u32, slot: u32) {
        if id >= INTRINSIC_BASE {
            self.sparse.insert(id, slot);
            return;
        }
        let index = (id >> PAGE_BITS) as usize;
        if self.pages.len() <= index {
            self.pages.resize_with(index + 1, || None);
        }
        let page = self.pages[index].get_or_insert_with(Page::new);
        page.slots[(id & PAGE_MASK) as usize] = slot;
        page.held += 1;
    }
    /** Forget where `id` lives, releasing its page once nothing on it is held. */
    fn unlink(&mut self, id: u32) {
        if id >= INTRINSIC_BASE {
            self.sparse.remove(&id);
            return;
        }
        let index = (id >> PAGE_BITS) as usize;
        let Some(page) = self.pages.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        page.slots[(id & PAGE_MASK) as usize] = NO_SLOT;
        page.held -= 1;
        if page.held == 0 {
            self.pages[index] = None;
        }
    }
    /** Keep only the entries `keep` accepts; the rest are freed. */
    pub fn retain(&mut self, mut keep: impl FnMut(&u32, &mut V) -> bool) {
        for slot in 0..self.entries.len() {
            let Some((id, value)) = self.entries[slot].as_mut() else {
                continue;
            };
            if keep(id, value) {
                continue;
            }
            let id = *id;
            self.entries[slot] = None;
            self.unlink(id);
            self.free.push(slot as u32);
            self.len -= 1;
        }
    }
    /** The identities held, in slot order. */
    pub fn keys(&self) -> impl Iterator<Item = &u32> {
        self.iter().map(|(id, _)| id)
    }
    /** The values held, in slot order. */
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }
    /** The values held, mutably, in slot order. */
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().flatten().map(|(_, value)| value)
    }
    /** The entries, in slot order: deterministic for a given history of inserts and removes. */
    pub fn iter(&self) -> Entries<'_, V> {
        Entries(self.entries.iter().flatten())
    }
}

/** The entries of a slab, in slot order. */
pub(in crate::v9) struct Entries<'a, V>(std::iter::Flatten<std::slice::Iter<'a, Option<(u32, V)>>>);

impl<'a, V> Iterator for Entries<'a, V> {
    type Item = (&'a u32, &'a V);
    /** The next identity and value. */
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(id, value)| (id, value))
    }
}

impl<'a, V> IntoIterator for &'a Arena<V> {
    type Item = (&'a u32, &'a V);
    type IntoIter = Entries<'a, V>;
    /** The entries, as `iter` yields them. */
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<V> FromIterator<(u32, V)> for Arena<V> {
    /** A slab holding the pairs; a repeated identity keeps its last value. */
    fn from_iter<I: IntoIterator<Item = (u32, V)>>(pairs: I) -> Self {
        let mut arena = Self::default();
        for (id, value) in pairs {
            arena.insert(id, value);
        }
        arena
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /** Dense and sparse identities both hold values, and an absent identity finds nothing. */
    #[test]
    fn dense_and_sparse_identities_hold_values() {
        let mut arena = Arena::default();
        assert_eq!(arena.insert(7, "dense"), None);
        assert_eq!(arena.insert(INTRINSIC_BASE + 3, "sparse"), None);
        assert_eq!(arena.get(&7), Some(&"dense"));
        assert_eq!(arena.get(&(INTRINSIC_BASE + 3)), Some(&"sparse"));
        assert_eq!(arena.get(&8), None);
        assert_eq!(arena.len(), 2);
    }

    /** Inserting an identity twice replaces the value and keeps one entry. */
    #[test]
    fn reinsert_replaces_without_growing() {
        let mut arena = Arena::default();
        arena.insert(1, 10);
        assert_eq!(arena.insert(1, 11), Some(10));
        assert_eq!(arena.get(&1), Some(&11));
        assert_eq!(arena.len(), 1);
    }

    /** A removed identity is absent, and its slot is reused by the next insert. */
    #[test]
    fn removed_identities_are_absent_and_slots_are_reused() {
        let mut arena = Arena::default();
        for id in 0..4 {
            arena.insert(id, id);
        }
        arena.retain(|id, _| *id != 1);
        assert_eq!(arena.get(&1), None);
        assert_eq!(arena.len(), 3);
        arena.insert(9, 9);
        assert_eq!(arena.entries.len(), 4, "the freed slot is reused");
        assert_eq!(arena.get(&9), Some(&9));
    }

    /** A page whose identities all go is released, so dead ranges do not accumulate. */
    #[test]
    fn emptied_pages_are_released() {
        let mut arena = Arena::default();
        arena.insert(5, ());
        assert!(arena.pages[0].is_some());
        arena.retain(|_, _| false);
        assert!(arena.pages[0].is_none());
        assert_eq!(arena.len(), 0);
    }

    /** Iteration follows slot order, which is the same for the same history of writes. */
    #[test]
    fn iteration_is_deterministic_for_a_history() {
        let build = || {
            let mut arena = Arena::default();
            for id in [3, 1, 2] {
                arena.insert(id, id * 10);
            }
            arena.retain(|id, _| *id != 1);
            arena.insert(4, 40);
            arena
                .iter()
                .map(|(id, value)| (*id, *value))
                .collect::<Vec<_>>()
        };
        assert_eq!(build(), build());
        // Id 4 takes the slot id 1 freed, so it iterates where id 1 was.
        assert_eq!(build(), [(3, 30), (4, 40), (2, 20)]);
    }

    /** A clone is a deep copy: writes to one side do not reach the other. */
    #[test]
    fn clones_are_independent() {
        let mut arena = Arena::default();
        arena.insert(2, 1);
        let mut copy = arena.clone();
        *copy.get_mut(&2).unwrap() = 5;
        assert_eq!(arena.get(&2), Some(&1));
        assert_eq!(copy.get(&2), Some(&5));
    }
}
