use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default, Clone)]
pub struct Queue {
    tracks: Vec<PathBuf>,
    current: Option<usize>,
    repeat: bool,
    shuffle: bool,
    history: Vec<usize>,
    seed: u64,
}

impl Queue {
    pub fn replace(&mut self, tracks: Vec<PathBuf>, selected: usize) {
        self.current = (selected < tracks.len()).then_some(selected);
        self.tracks = tracks;
        self.history.clear();

        self.seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
            | 1;
    }

    pub fn current(&self) -> Option<&PathBuf> {
        self.current.and_then(|i| self.tracks.get(i))
    }

    pub fn peek_next(&self) -> Option<PathBuf> {
        let mut preview = self.clone();
        preview.advance()
    }

    pub fn advance(&mut self) -> Option<PathBuf> {
        let i = self.current?;

        if self.shuffle && self.tracks.len() > 1 {
            let candidates: Vec<usize> = (0..self.tracks.len())
                .filter(|&n| n != i && !self.history.contains(&n))
                .collect();

            if candidates.is_empty() {
                if !self.repeat {
                    self.current = None;
                    return None;
                }

                self.history.clear();
                return self.advance();
            }

            self.history.push(i);

            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;

            self.current = Some(candidates[self.seed as usize % candidates.len()]);
        } else {
            self.current = if i + 1 < self.tracks.len() {
                Some(i + 1)
            } else if self.repeat {
                Some(0)
            } else {
                None
            };
        }

        self.current().cloned()
    }

    pub fn previous(&mut self) -> Option<PathBuf> {
        let i = self.current?;

        self.current = if self.shuffle {
            Some(self.history.pop().unwrap_or(i))
        } else if i > 0 {
            Some(i - 1)
        } else if self.repeat {
            Some(self.tracks.len().saturating_sub(1))
        } else {
            Some(0)
        };

        self.current().cloned()
    }

    pub fn set_repeat(&mut self, repeat: bool) {
        self.repeat = repeat;
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
        self.history.clear();
    }

    pub fn snapshot(&self) -> Vec<PathBuf> {
        self.tracks.clone()
    }

    pub fn select(&mut self, index: usize) -> Option<PathBuf> {
        if index >= self.tracks.len() {
            return None;
        }

        if let Some(current) = self.current {
            if current != index {
                self.history.push(current);
            }
        }

        self.current = Some(index);
        self.current().cloned()
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.tracks.len() || self.current == Some(index) {
            return false;
        }

        self.tracks.remove(index);

        if let Some(current) = self.current {
            if current > index {
                self.current = Some(current - 1);
            }
        }

        self.history.clear();
        true
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return false;
        }

        let item = self.tracks.remove(from);
        self.tracks.insert(to, item);

        self.current = self.current.map(|current| {
            if current == from {
                to
            } else if from < current && current <= to {
                current - 1
            } else if to <= current && current < from {
                current + 1
            } else {
                current
            }
        });

        self.history.clear();
        true
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.history.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue() -> Queue {
        let mut queue = Queue::default();
        queue.replace(vec!["a.mp3".into(), "b.mp3".into()], 0);
        queue
    }

    #[test]
    fn advances() {
        let mut queue = queue();
        assert_eq!(queue.advance(), Some("b.mp3".into()));
        assert_eq!(queue.advance(), None);
    }

    #[test]
    fn repeats() {
        let mut queue = queue();
        queue.set_repeat(true);
        assert_eq!(queue.advance(), Some("b.mp3".into()));
        assert_eq!(queue.advance(), Some("a.mp3".into()));
    }

    #[test]
    fn goes_back() {
        let mut queue = queue();
        queue.advance();
        assert_eq!(queue.previous(), Some("a.mp3".into()));
    }

    #[test]
    fn empty_queue() {
        let mut queue = Queue::default();
        assert!(queue.advance().is_none());
        assert!(queue.previous().is_none());
    }

    #[test]
    fn shuffle_avoids_repeating_tracks() {
        let mut queue = Queue::default();

        queue.replace(vec!["a.mp3".into(), "b.mp3".into(), "c.mp3".into()], 0);

        queue.set_shuffle(true);

        let first = queue.advance().unwrap();
        let second = queue.advance().unwrap();

        assert_ne!(first, second);
        assert_ne!(first, PathBuf::from("a.mp3"));
        assert_ne!(second, PathBuf::from("a.mp3"));
        assert!(queue.advance().is_none());
    }
}
