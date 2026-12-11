use std::collections::{HashMap, VecDeque};

use desktop_models::{AheadBehind, CommitSha};

const MAXIMUM_ENTRIES: usize = 2500;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AheadBehindKey {
    pub from: CommitSha,
    pub to: CommitSha,
}

#[derive(Clone, Debug, Default)]
pub struct AheadBehindCache {
    values: HashMap<AheadBehindKey, Option<AheadBehind>>,
    order: VecDeque<AheadBehindKey>,
    queue: VecDeque<AheadBehindKey>,
    in_flight: Option<AheadBehindKey>,
}

impl AheadBehindCache {
    pub fn get(&self, key: &AheadBehindKey) -> Option<AheadBehind> {
        self.values.get(key).copied().flatten()
    }

    pub fn request(&mut self, key: AheadBehindKey) -> bool {
        let is_known = self.values.contains_key(&key)
            || self.in_flight.as_ref() == Some(&key)
            || self.queue.contains(&key);
        if !is_known {
            self.queue.push_back(key);
        }
        !is_known
    }

    pub fn start_next(&mut self) -> Option<AheadBehindKey> {
        if self.in_flight.is_some() {
            return None;
        }
        self.in_flight = self.queue.pop_front();
        self.in_flight.clone()
    }

    pub fn finish(&mut self, key: AheadBehindKey, value: Option<AheadBehind>) {
        if self.in_flight.as_ref() == Some(&key) {
            self.in_flight = None;
        }
        if self.values.insert(key.clone(), value).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > MAXIMUM_ENTRIES {
            if let Some(oldest) = self.order.pop_front() {
                self.values.remove(&oldest);
            }
        }
    }

    pub fn discard_pending(&mut self) {
        self.queue.clear();
    }

    pub const fn is_busy(&self) -> bool {
        self.in_flight.is_some()
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{AheadBehind, CommitSha};

    use super::{AheadBehindCache, AheadBehindKey, MAXIMUM_ENTRIES};

    fn sha(seed: usize) -> CommitSha {
        CommitSha::new(&format!("{seed:040x}")).unwrap()
    }

    fn key(from: usize, to: usize) -> AheadBehindKey {
        AheadBehindKey {
            from: sha(from),
            to: sha(to),
        }
    }

    #[test]
    fn computes_each_pair_once_and_one_at_a_time() {
        let mut cache = AheadBehindCache::default();
        assert!(cache.request(key(1, 2)));
        assert!(!cache.request(key(1, 2)));
        assert!(cache.request(key(1, 3)));
        assert_eq!(cache.start_next(), Some(key(1, 2)));
        assert_eq!(cache.start_next(), None);
        assert!(!cache.request(key(1, 2)));
        let value = AheadBehind {
            ahead: 1,
            behind: 4,
        };
        cache.finish(key(1, 2), Some(value));
        assert_eq!(cache.get(&key(1, 2)), Some(value));
        assert!(!cache.request(key(1, 2)));
        assert_eq!(cache.start_next(), Some(key(1, 3)));
        cache.finish(key(1, 3), None);
        assert_eq!(cache.get(&key(1, 3)), None);
        assert!(!cache.request(key(1, 3)));
        assert!(!cache.is_busy());
    }

    #[test]
    fn drops_the_queue_and_the_oldest_entries() {
        let mut cache = AheadBehindCache::default();
        cache.request(key(1, 2));
        cache.discard_pending();
        assert_eq!(cache.start_next(), None);
        for to in 0..=MAXIMUM_ENTRIES {
            cache.finish(key(0, to), Some(AheadBehind::default()));
        }
        assert_eq!(cache.get(&key(0, 0)), None);
        assert_eq!(
            cache.get(&key(0, MAXIMUM_ENTRIES)),
            Some(AheadBehind::default())
        );
    }
}
