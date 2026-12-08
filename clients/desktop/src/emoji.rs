//! Every emoji the picker offers, in Unicode's groups and order, made from
//! Unicode's emoji-test.txt by dev/emoji-list.py (those the Linux emoji
//! font draws, without skin tones).

use std::sync::OnceLock;

pub struct Emoji {
    pub group: &'static str,
    pub emoji: &'static str,
    pub name: &'static str,
}

/// The groups, with the emoji that stands for each on the picker's tabs.
pub const GROUPS: [(&str, &str); 9] = [
    ("Smileys & Emotion", "😀"),
    ("People & Body", "👋"),
    ("Animals & Nature", "🐻"),
    ("Food & Drink", "🍔"),
    ("Travel & Places", "✈️"),
    ("Activities", "⚽"),
    ("Objects", "💡"),
    ("Symbols", "❤️"),
    ("Flags", "🏁"),
];

pub fn all() -> &'static [Emoji] {
    static ALL: OnceLock<Vec<Emoji>> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../assets/emoji.txt")
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                Some(Emoji { group: parts.next()?, emoji: parts.next()?, name: parts.next()? })
            })
            .collect()
    })
}

/// Those with a word in their name starting with each word of `query`
/// ("cat" finds "grinning cat", not "identification card"); all when it is
/// empty.
pub fn matching(query: &str) -> Vec<&'static Emoji> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let starts =
        |name: &str, w: &str| name.split(|c: char| !c.is_alphanumeric()).any(|n| n.to_lowercase().starts_with(w));
    all().iter().filter(|e| words.iter().all(|w| starts(e.name, w))).collect()
}

#[cfg(test)]
mod tests {
    use super::{GROUPS, all, matching};

    #[test]
    fn the_list_has_every_group_and_finds_by_name() {
        assert!(all().len() > 1500);
        for (group, _) in GROUPS {
            assert!(all().iter().any(|e| e.group == group), "{group}");
        }
        assert!(matching("thumbs UP").iter().any(|e| e.emoji == "👍"));
        assert!(matching("no such emoji").is_empty());
        assert!(!matching("cat").iter().any(|e| e.name.contains("identification")));
    }
}
