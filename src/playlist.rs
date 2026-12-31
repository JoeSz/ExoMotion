//! The playlist: its order, what comes next, repeating and shuffling. It knows nothing of mpv or the window.
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Stays the same wherever the item is moved.
    pub id: u64,
    pub file: String,
}

#[derive(Clone, Default)]
pub struct Playlist {
    pub items: Vec<Item>,
    now: Option<u64>,
    last_id: u64,
    pub repeat: Repeat,
    /// The ids in the order of playing, when it is shuffled.
    shuffled: Option<Vec<u64>>,
}

/// A number nobody can guess before (the hasher of Rust begins with one).
fn chance(below: usize) -> usize {
    (RandomState::new().build_hasher().finish() % below.max(1) as u64) as usize
}

fn mix(ids: &mut [u64]) {
    for at in (1..ids.len()).rev() {
        ids.swap(at, chance(at + 1));
    }
}

impl Playlist {
    /// A new list; `begin`: the file that is played now.
    pub fn replace(&mut self, files: &[String], begin: Option<&str>) {
        self.items.clear();
        self.now = None;
        self.append(files);
        self.now =
            begin.and_then(|begin| self.items.iter().find(|item| item.file == begin)).map(|item| item.id);
        self.set_shuffled(self.shuffled.is_some());
    }

    /// The rest of the folder has been found: it comes around what is there, which goes on.
    pub fn surround(&mut self, files: &[String]) {
        let [only] = &self.items[..] else { return };
        if let Some(at) = files.iter().position(|file| *file == only.file) {
            let only = only.clone();
            self.items.clear();
            self.append(files);
            self.items[at] = only;
            self.set_shuffled(self.shuffled.is_some());
        }
    }

    pub fn add(&mut self, files: &[String]) {
        let before = self.items.len();
        self.append(files);
        let mut new: Vec<u64> = self.items[before..].iter().map(|item| item.id).collect();
        let now = self.now;
        if let Some(order) = &mut self.shuffled {
            // Somewhere among those that are still to come.
            mix(&mut new);
            let played = now.and_then(|now| order.iter().position(|id| *id == now)).map_or(0, |at| at + 1);
            for id in new {
                order.insert(played + chance(order.len() - played + 1), id);
            }
        }
    }

    fn append(&mut self, files: &[String]) {
        for file in files {
            self.last_id += 1;
            self.items.push(Item { id: self.last_id, file: file.clone() });
        }
    }

    pub fn now(&self) -> Option<&Item> {
        self.items.iter().find(|item| Some(item.id) == self.now)
    }

    /// Begins with this one; gives its file.
    pub fn choose(&mut self, id: u64) -> Option<String> {
        let file = self.items.iter().find(|item| item.id == id)?.file.clone();
        self.now = Some(id);
        Some(file)
    }

    /// The one that is played stays the one that is played, even when it is no longer in the list; then the next one is the
    /// one that followed it.
    pub fn remove(&mut self, id: u64) {
        let follows = if self.now == Some(id) { self.step(-1) } else { self.now };
        self.items.retain(|item| item.id != id);
        if let Some(order) = &mut self.shuffled {
            order.retain(|other| *other != id);
        }
        self.now = follows.filter(|follows| *follows != id);
    }

    /// To this place, counted without the item itself.
    pub fn move_to(&mut self, id: u64, place: usize) {
        if let Some(from) = self.items.iter().position(|item| item.id == id) {
            let item = self.items.remove(from);
            self.items.insert(place.min(self.items.len()), item);
        }
    }

    pub fn is_shuffled(&self) -> bool {
        self.shuffled.is_some()
    }

    /// Shuffled: the one that is played now is the first, all others follow, each once.
    pub fn set_shuffled(&mut self, on: bool) {
        self.shuffled = on.then(|| {
            let mut ids: Vec<u64> =
                self.items.iter().map(|item| item.id).filter(|id| Some(*id) != self.now).collect();
            mix(&mut ids);
            self.now
                .into_iter()
                .filter(|now| self.items.iter().any(|item| item.id == *now))
                .chain(ids)
                .collect()
        });
    }

    /// The id before (-1) or after (1) the one of now; at the end `None`.
    fn step(&self, by: isize) -> Option<u64> {
        let ids: Vec<u64> =
            self.shuffled.clone().unwrap_or_else(|| self.items.iter().map(|item| item.id).collect());
        match self.now.and_then(|now| ids.iter().position(|id| *id == now)) {
            Some(at) => at.checked_add_signed(by).and_then(|at| ids.get(at)).copied(),
            None => ids.first().copied().filter(|_| by > 0),
        }
    }

    /// The next file; with "repeat all" the first one after the last. (Repeating one is a matter of the end of a file, not of
    /// the button "Next".)
    pub fn next(&mut self) -> Option<String> {
        let next = self.step(1).or_else(|| {
            if self.repeat != Repeat::All {
                return None;
            }
            if self.shuffled.is_some() {
                // Another order for the next round.
                self.now = None;
                self.set_shuffled(true);
            }
            self.now = None;
            self.step(1)
        });
        next.and_then(|id| self.choose(id))
    }

    pub fn previous(&mut self) -> Option<String> {
        self.step(-1).and_then(|id| self.choose(id))
    }

    /// Whether "Next" would find something.
    pub fn has_next(&self) -> bool {
        self.step(1).is_some() || (self.repeat == Repeat::All && !self.items.is_empty())
    }

    pub fn has_previous(&self) -> bool {
        self.now.is_some() && self.step(-1).is_some()
    }

    pub fn clear(&mut self) {
        self.replace(&[], None);
    }

    pub fn ids(&self) -> Vec<u64> {
        self.items.iter().map(|item| item.id).collect()
    }

    pub fn files(&self) -> Vec<String> {
        self.items.iter().map(|item| item.file.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(files: &str, begin: &str) -> Playlist {
        let files: Vec<String> = files.chars().map(String::from).collect();
        let mut list = Playlist::default();
        list.replace(&files, Some(begin));
        list
    }

    fn text(list: &Playlist) -> String {
        list.files().concat()
    }

    fn id(list: &Playlist, file: &str) -> u64 {
        list.items.iter().find(|item| item.file == file).unwrap().id
    }

    #[test]
    fn goes_forward_and_back_and_stops_at_the_ends() {
        let mut list = list("abc", "b");
        assert_eq!(list.next().as_deref(), Some("c"));
        assert!(!list.has_next());
        assert_eq!(list.next(), None);
        // Still the last one.
        assert_eq!(list.previous().as_deref(), Some("b"));
        assert_eq!(list.previous().as_deref(), Some("a"));
        assert_eq!((list.has_previous(), list.previous()), (false, None));
        list.repeat = Repeat::All;
        list.next();
        list.next();
        assert_eq!(list.next().as_deref(), Some("a"));
    }

    #[test]
    fn the_folder_comes_around_the_file_that_is_played() {
        let mut list = list("b", "b");
        let before = list.now().unwrap().id;
        list.surround(&["a".into(), "b".into(), "c".into()]);
        assert_eq!((text(&list), list.now().unwrap().id), ("abc".into(), before));
        assert_eq!(list.next().as_deref(), Some("c"));
        // Meanwhile the user has made his own list: it stays.
        list.surround(&["x".into(), "a".into()]);
        assert_eq!(text(&list), "abc");
    }

    #[test]
    fn removing_the_one_that_is_played_goes_on_behind_it() {
        let mut list = list("abc", "b");
        list.remove(id(&list, "b"));
        assert_eq!((text(&list), list.next().as_deref()), ("ac".into(), Some("c")));
        let mut first = super::tests::list("abc", "a");
        first.remove(id(&first, "a"));
        assert_eq!(first.next().as_deref(), Some("b"));
    }

    #[test]
    fn moving_keeps_the_one_that_is_played() {
        let mut list = list("abcd", "a");
        list.move_to(id(&list, "a"), 2);
        assert_eq!((text(&list), list.next().as_deref()), ("bcad".into(), Some("d")));
        list.move_to(id(&list, "b"), 99);
        assert_eq!(text(&list), "cadb");
    }

    #[test]
    fn shuffled_plays_each_one_once() {
        let mut list = list("abcdefgh", "c");
        list.set_shuffled(true);
        list.add(&["i".into()]);
        let mut played = vec!["c".to_string()];
        while let Some(file) = list.next() {
            played.push(file);
        }
        assert_eq!((played.len(), played[0].as_str()), (9, "c"));
        let last = played[played.len() - 2].clone();
        assert_eq!(list.previous(), Some(last));
        played.sort();
        assert_eq!(played.concat(), "abcdefghi");
        // The order of the list itself is as it was.
        assert_eq!(text(&list), "abcdefghi");
        list.repeat = Repeat::All;
        (0..20).for_each(|_| assert!(list.next().is_some()));
    }

    #[test]
    fn an_empty_list_has_nothing() {
        let mut list = Playlist { repeat: Repeat::All, ..Playlist::default() };
        list.surround(&["a".into()]);
        list.set_shuffled(true);
        assert_eq!((list.next(), list.previous(), list.has_next()), (None, None, false));
    }
}
