//! The items of a list or an array. In C#, `List<T>` and arrays are
//! reference types: two variables can hold the same list, and adding to it
//! through one shows through the other. [`Items`] does the same: cloning a
//! value shares the items, and [`Items::fresh`] makes a separate copy.

use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::node::Value;
use crate::vocab::Elem;

#[derive(Debug, Default)]
struct Inner {
    items: Vec<Value>,
    /// Goes up with every change, so For each can tell the list changed
    /// under it, as C# does.
    version: u64,
}

/// A list's or an array's items, shared like a C# reference.
#[derive(Clone)]
pub struct Items {
    pub elem: Elem,
    cell: Arc<Mutex<Inner>>,
}

impl Items {
    pub fn new(elem: Elem, items: Vec<Value>) -> Self {
        Self {
            elem,
            cell: Arc::new(Mutex::new(Inner { items, version: 0 })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while locked can't leave half a change: keep going.
        self.cell.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A copy of the items, shared with nothing.
    pub fn fresh(&self) -> Self {
        Self::new(self.elem, self.to_vec().iter().map(Value::fresh).collect())
    }

    pub fn to_vec(&self) -> Vec<Value> {
        self.lock().items.clone()
    }

    pub fn len(&self) -> usize {
        self.lock().items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, i: usize) -> Option<Value> {
        self.lock().items.get(i).cloned()
    }

    pub fn version(&self) -> u64 {
        self.lock().version
    }

    /// Change the items, counting it as a change.
    pub fn change<R>(&self, f: impl FnOnce(&mut Vec<Value>) -> R) -> R {
        let mut inner = self.lock();
        inner.version += 1;
        f(&mut inner.items)
    }

    /// Put `item` in slot `i`, not counting it as a change: for arrays,
    /// whose For each doesn't mind its slots being set.
    pub fn set(&self, i: usize, item: Value) {
        if let Some(slot) = self.lock().items.get_mut(i) {
            *slot = item;
        }
    }

    /// The same list, not just the same items: C#'s `==` on two lists.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cell, &other.cell)
    }
}

impl PartialEq for Items {
    fn eq(&self, other: &Self) -> bool {
        self.same(other) || (self.elem == other.elem && self.to_vec() == other.to_vec())
    }
}

impl std::fmt::Debug for Items {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Items")
            .field("elem", &self.elem)
            .field("items", &self.to_vec())
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    elem: Elem,
    items: Vec<Value>,
}

impl Serialize for Items {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Saved {
            elem: self.elem,
            items: self.to_vec(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Items {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = Saved::deserialize(d)?;
        Ok(Self::new(s.elem, s.items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_is_the_same_list_and_fresh_is_not() {
        let a = Items::new(Elem::Int, vec![Value::Int(1)]);
        let b = a.clone();
        b.change(|v| v.push(Value::Int(2)));
        assert_eq!(a.len(), 2, "the same list, as two C# variables holding it");
        assert!(a.same(&b));
        let c = a.fresh();
        c.change(|v| v.clear());
        assert_eq!(a.len(), 2);
        assert!(!a.same(&c));
        assert!(a.version() > 0);
    }
}
