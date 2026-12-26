//! Hidden wallpapers, like hiding a game in the Steam library: they leave the Installed grid
//! (and the random picks) until they are shown again. Nothing is deleted.

use std::collections::BTreeSet;

/// Hides or shows every wallpaper in `keys`. Returns how many really changed.
pub fn set_hidden(hidden: &mut BTreeSet<String>, keys: impl IntoIterator<Item = String>, hide: bool) -> usize {
    keys.into_iter().filter(|key| if hide { hidden.insert(key.clone()) } else { hidden.remove(key) }).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|key| key.to_string()).collect()
    }

    #[test]
    fn hiding_and_showing_counts_only_real_changes() {
        let mut hidden = BTreeSet::new();
        assert_eq!(set_hidden(&mut hidden, keys(&["1", "2", "3"]), true), 3);
        // "2" is hidden already, "4" is new.
        assert_eq!(set_hidden(&mut hidden, keys(&["2", "4"]), true), 1);
        assert_eq!(hidden.len(), 4);
        // "9" was never hidden.
        assert_eq!(set_hidden(&mut hidden, keys(&["1", "9"]), false), 1);
        assert!(!hidden.contains("1") && hidden.contains("2"));
    }
}
