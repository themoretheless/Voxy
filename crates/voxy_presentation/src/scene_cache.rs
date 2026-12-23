//! Keyed resources that outlive the scene which first asked for them.
use std::collections::BTreeMap;

/// What one resource was built from, and how to tell that it still applies.
pub trait Provenance {
    /// Where the sources are read from.
    type Project: ?Sized;
    /// Whether building the resource again would read the same sources.
    fn current(&self, project: &Self::Project) -> bool;
}

/// For caches that live no longer than one immutable package.
impl Provenance for () {
    type Project = ();
    fn current(&self, (): &()) -> bool {
        true
    }
}

#[derive(Clone, Debug)]
struct Entry<V, S> {
    value: V,
    inputs: S,
    bytes: u64,
    scene: u64,
}

/// Keyed resources with a byte bound on the ones the current scene ignores.
#[derive(Clone, Debug)]
pub struct SceneCache<K, V, S = ()> {
    entries: BTreeMap<K, Entry<V, S>>,
    /// Scenes count in twos. A resource prepared ahead takes the odd number in
    /// between: idle, yet wanted sooner than what the last scene left behind.
    scene: u64,
}

impl<K, V, S> Default for SceneCache<K, V, S> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            scene: 2,
        }
    }
}

impl<K: Ord + Clone, V, S: Provenance + PartialEq> SceneCache<K, V, S> {
    /// Start resolving another scene. Entries it does not touch become idle.
    pub fn begin_scene(&mut self) {
        self.scene += 2;
    }

    /// Add a resource of the current scene.
    pub fn insert(&mut self, key: K, value: V, inputs: S, bytes: u64) {
        self.insert_at(self.scene, key, value, inputs, bytes);
    }

    /// Keep a resource prepared for a later scene.
    pub fn insert_idle(&mut self, key: K, value: V, inputs: S, bytes: u64) {
        self.insert_at(self.scene - 1, key, value, inputs, bytes);
    }

    fn insert_at(&mut self, scene: u64, key: K, value: V, inputs: S, bytes: u64) {
        self.entries.insert(
            key,
            Entry {
                value,
                inputs,
                bytes,
                scene,
            },
        );
    }

    /// An entry whose sources are unchanged. A stale one is dropped.
    pub fn get(&mut self, key: &K, project: &S::Project) -> Option<&V> {
        if !self.entries.get(key)?.inputs.current(project) {
            self.entries.remove(key);
            return None;
        }
        let entry = self.entries.get_mut(key)?;
        entry.scene = self.scene;
        Some(&entry.value)
    }

    /// An entry as it is, without checking or marking it.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|entry| &entry.value)
    }

    /// Like [`Self::get`], but moves the resource and its provenance out.
    pub fn take(&mut self, key: &K, project: &S::Project) -> Option<(V, S)> {
        let entry = self.entries.remove(key)?;
        entry
            .inputs
            .current(project)
            .then_some((entry.value, entry.inputs))
    }

    /// Evict idle entries, longest unused first, until they fit the budget.
    pub fn trim(&mut self, budget: u64) {
        let mut held = self.idle_bytes();
        if held <= budget {
            return;
        }
        let mut idle: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.scene < self.scene)
            .map(|(key, entry)| (entry.scene, key.clone(), entry.bytes))
            .collect();
        idle.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_, key, bytes) in idle {
            if held <= budget {
                break;
            }
            held -= bytes;
            self.entries.remove(&key);
        }
    }

    /// Adopt what a prepared scene uses. An equal entry keeps its identity.
    pub fn absorb(&mut self, used: Self) {
        for (key, entry) in used.entries {
            match self.entries.get_mut(&key) {
                Some(own) if own.inputs == entry.inputs => {
                    own.scene = own.scene.max(self.scene - 1);
                }
                _ => self.insert_idle(key, entry.value, entry.inputs, entry.bytes),
            }
        }
    }

    /// Entries the current scene asked for.
    #[must_use]
    pub fn used(&self) -> Self
    where
        V: Clone,
        S: Clone,
    {
        let used = |(_, entry): &(&K, &Entry<V, S>)| entry.scene == self.scene;
        Self {
            entries: self
                .entries
                .iter()
                .filter(used)
                .map(|(key, entry)| (key.clone(), entry.clone()))
                .collect(),
            scene: self.scene,
        }
    }

    /// Make the entries of a scene that starts now the current ones.
    pub fn enter(&mut self, used: Self) {
        self.begin_scene();
        for (key, entry) in used.entries {
            self.insert(key, entry.value, entry.inputs, entry.bytes);
        }
    }

    /// Bytes that `scenes` keep alive beyond the current one.
    pub fn pinned<'a>(&self, scenes: impl Iterator<Item = &'a Self>) -> u64
    where
        K: 'a,
        V: 'a,
        S: 'a,
    {
        let entries: BTreeMap<_, _> = scenes.flat_map(|scene| &scene.entries).collect();
        let current = |key: &K| self.entries.get(key).is_some_and(|e| e.scene == self.scene);
        let extra = entries.iter().filter(|(key, _)| !current(key));
        extra.map(|(_, entry)| entry.bytes).sum()
    }

    /// Bytes of every entry.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.entries.values().map(|entry| entry.bytes).sum()
    }

    /// Bytes of the entries the current scene has not asked for.
    #[must_use]
    pub fn idle_bytes(&self) -> u64 {
        let idle = self.entries.values().filter(|e| e.scene < self.scene);
        idle.map(|entry| entry.bytes).sum()
    }

    /// Drop the entries whose value fails the test.
    pub fn retain(&mut self, mut keep: impl FnMut(&V) -> bool) {
        self.entries.retain(|_, entry| keep(&entry.value));
    }

    /// Whether nothing is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drop every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Keys in order.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.keys()
    }

    /// Resources in key order.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.values().map(|entry| &entry.value)
    }

    /// Number of entries, idle ones included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_cache_keeps_a_scene_through_another_and_back() {
        let mut cache = SceneCache::default();
        cache.insert("shared", 1, (), 10);
        cache.insert("first", 2, (), 20);
        assert_eq!(cache.idle_bytes(), 0);
        cache.begin_scene();
        assert_eq!(cache.get(&"shared", &()), Some(&1));
        cache.insert("second", 3, (), 30);
        assert_eq!(cache.idle_bytes(), 20);
        assert_eq!(cache.bytes(), 60);
        cache.trim(20);
        cache.begin_scene();
        assert_eq!(cache.get(&"first", &()), Some(&2));
        assert_eq!(cache.idle_bytes(), 40);
        // The scene in use stays whatever the budget is.
        cache.trim(0);
        assert_eq!(cache.keys().copied().collect::<Vec<_>>(), ["first"]);
    }
}
