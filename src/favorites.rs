//! Favorite tunnels (key `f`), shown in the upper 20% of the list.
//!
//! Any number of tunnels can be favorites; the top section shows `VISIBLE_FAVORITES` of them at a
//! time and scrolls for the rest. Like the rest of the settings they live in a system location (the program always runs
//! elevated): `/etc/wgctui-favorites.conf` on Linux, `%ProgramData%\wgctui\wgctui-favorites.conf`
//! on Windows. One tunnel name per line, `#` for comments.

use std::{fs, io, path::Path};

/// How many favorites the top section shows at once (it scrolls if there are more).
pub const VISIBLE_FAVORITES: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favorites {
    names: Vec<String>,
}

/// Result of pressing `f` on a tunnel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggled {
    Added,
    Removed,
}

impl Favorites {
    pub fn load() -> Self {
        Self::load_from(crate::wg::favorites_path())
    }

    pub fn load_from(path: impl AsRef<Path>) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let mut names: Vec<String> = Vec::new();
        for line in text.lines() {
            let name = line.trim();
            if name.is_empty() || name.starts_with('#') || names.iter().any(|n| n == name) {
                continue;
            }
            names.push(name.to_string());
        }
        Favorites { names }
    }

    pub fn save_to(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let mut text = String::from("# wgctui favorites (one tunnel per line)\n");
        for name in &self.names {
            text.push_str(name);
            text.push('\n');
        }
        fs::write(path, text)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Add `name` if it is not a favorite or remove it if it is.
    pub fn toggle(&mut self, name: &str) -> Toggled {
        if let Some(pos) = self.names.iter().position(|n| n == name) {
            self.names.remove(pos);
            Toggled::Removed
        } else {
            self.names.push(name.to_string());
            Toggled::Added
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_number_of_favorites_can_be_added() {
        let mut f = Favorites::default();
        for n in ["a", "b", "c", "d", "e"] {
            assert_eq!(f.toggle(n), Toggled::Added);
        }
        assert_eq!(f.len(), 5);
        assert_eq!(f.toggle("b"), Toggled::Removed);
        assert!(!f.contains("b") && f.contains("e"));
    }

    #[test]
    fn parsing_ignores_comments_and_duplicates() {
        let f = Favorites::parse("# x\n a \n\na\nb\nc\nd\n");
        assert_eq!(f.names, ["a", "b", "c", "d"]);
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = std::env::temp_dir().join(format!("wgctui-fav-{}.conf", std::process::id()));
        let mut f = Favorites::default();
        f.toggle("home");
        f.toggle("work");
        f.save_to(&path).unwrap();
        assert_eq!(Favorites::load_from(&path), f);
        let _ = fs::remove_file(path);
    }
}
