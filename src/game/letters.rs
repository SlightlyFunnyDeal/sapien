//! Our own letters, heavy and wide like a home computer's, as pixels to draw
//! among the sprites.

use super::sprite::CLEAR;

/// What a letter is drawn in, where the art isn't clear.
pub(in crate::game) const INK: char = '#';
/// How tall they all are.
pub(in crate::game) const HEIGHT: usize = 5;
/// Our two alphabets. Both have the same characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Alphabet {
    /// Uprights 2 pixels thick, for nearly everything.
    Heavy,
    /// Mostly 3 pixels wide, for the manual's pages.
    Print,
}

/// Each good's icon, in the order of the goods and in the same form as a
/// letter, drawn in [`INK`] like one.
const ICONS: &str = include_str!("../../assets/sprites/goods.txt");

impl Alphabet {
    /// Each line is a capital, a digit or a mark, and its rows from the top.
    const fn source(self) -> &'static str {
        match self {
            Self::Heavy => include_str!("../../assets/sprites/letters.txt"),
            Self::Print => include_str!("../../assets/sprites/print.txt"),
        }
    }

    /// How wide a space is, and any character there is no letter for.
    const fn space(self) -> usize {
        match self {
            Self::Heavy => 4,
            Self::Print => 3,
        }
    }

    /// The rows of the art on the line that starts with `key`.
    fn glyph(self, key: char) -> Option<impl Iterator<Item = &'static str>> {
        let line = self.source().lines().find(|line| line.starts_with(key))?;
        Some(line.split(' ').skip(1))
    }

    /// Whether every character of `text` has a letter, a space being one.
    pub fn is_drawable(self, text: &str) -> bool {
        text.chars()
            .all(|letter| letter == ' ' || self.glyph(letter.to_ascii_uppercase()).is_some())
    }

    /// The rows of `text` in capitals, with a clear column between letters.
    pub fn rows(self, text: &str) -> Vec<String> {
        debug_assert!(
            self.is_drawable(text),
            "no letter for a character of {text:?}"
        );
        let mut rows = vec![String::new(); HEIGHT];
        for letter in text.chars() {
            if let Some(drawn) = self.glyph(letter.to_ascii_uppercase()) {
                for (row, pixels) in rows.iter_mut().zip(drawn) {
                    row.push_str(pixels);
                    row.push(CLEAR);
                }
            } else {
                for row in &mut rows {
                    row.extend(std::iter::repeat_n(CLEAR, self.space()));
                }
            }
        }
        for row in &mut rows {
            row.pop();
        }
        rows
    }

    /// How many pixels wide `text` is.
    pub fn width(self, text: &str) -> usize {
        self.rows(text)[0].len()
    }

    /// `text` in lines no wider than `pixels`, broken between words. A word
    /// wider than that has a line of its own.
    pub fn wrapped(self, text: &str, pixels: usize) -> Vec<String> {
        broken(text, |line| self.width(line) <= pixels)
    }
}

/// `text` in lines that each fit, broken between words. A word that does not
/// fit has a line of its own.
pub(in crate::game) fn broken(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if fits(&format!("{line} {word}")) => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// The rows of `text` in heavy letters, as nearly everything is.
pub(in crate::game) fn rows(text: &str) -> Vec<String> {
    Alphabet::Heavy.rows(text)
}

/// The rows of `text` with as much room for every character, so a table's lines
/// stay in line. All but M and W fit it.
pub(in crate::game) fn in_columns(text: &str) -> Vec<String> {
    let widest = width("O");
    joined(
        text.chars()
            .map(|letter| centred(rows(&letter.to_string()), widest)),
    )
}

/// The rows of two texts, one at each end of `width` pixels.
pub(in crate::game) fn spread(left: &str, right: &str, width: usize) -> Vec<String> {
    let both = rows(left).into_iter().zip(rows(right));
    both.map(|(left, right)| {
        let gap = width.saturating_sub(left.len() + right.len());
        left + &CLEAR.to_string().repeat(gap) + &right
    })
    .collect()
}

/// The rows of the icon of the good that is `index` in the order of the
/// goods.
pub(in crate::game) fn icon(index: usize) -> Vec<String> {
    let line = ICONS.lines().nth(index).unwrap_or_default();
    line.split(' ').skip(1).map(String::from).collect()
}

/// Rows with their [`INK`] in `ink` instead.
pub(in crate::game) fn inked(rows: Vec<String>, ink: char) -> Vec<String> {
    let swap = |row: String| row.replace(INK, &ink.to_string());
    rows.into_iter().map(swap).collect()
}

/// Rows of the same height side by side, with a clear column between each.
pub(in crate::game) fn joined(parts: impl IntoIterator<Item = Vec<String>>) -> Vec<String> {
    let mut rows = vec![String::new(); HEIGHT];
    for part in parts.into_iter().filter(|part| !part.is_empty()) {
        for (row, pixels) in rows.iter_mut().zip(part) {
            if !row.is_empty() {
                row.push(CLEAR);
            }
            row.push_str(&pixels);
        }
    }
    rows
}

/// How many pixels wide `text` is in heavy letters.
pub(in crate::game) fn width(text: &str) -> usize {
    Alphabet::Heavy.width(text)
}

/// `text` in heavy letters, in lines no wider than `pixels`.
pub(in crate::game) fn wrapped(text: &str, pixels: usize) -> Vec<String> {
    Alphabet::Heavy.wrapped(text, pixels)
}

/// Rows in the middle of `width` pixels, each cut at the right when it is
/// wider.
pub(in crate::game) fn centred(rows: Vec<String>, width: usize) -> Vec<String> {
    let pad = |count| CLEAR.to_string().repeat(count);
    let middle = |row: String| {
        let drawn = &row[..row.len().min(width)];
        let left = (width - drawn.len()) / 2;
        pad(left) + drawn + &pad(width - left - drawn.len())
    };
    rows.into_iter().map(middle).collect()
}

/// Rows drawn `times` as large.
pub(in crate::game) fn enlarged(rows: &[String], times: usize) -> Vec<String> {
    let wide = |row: &String| -> String {
        let pixels = row.chars();
        pixels
            .flat_map(|pixel| std::iter::repeat_n(pixel, times))
            .collect()
    };
    rows.iter()
        .flat_map(|row| std::iter::repeat_n(wide(row), times))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_drawn_in_capitals_with_marks_and_wraps_between_words() {
        assert_eq!(rows("go, now!"), rows("GO, NOW!"));
        assert!(Alphabet::Heavy.is_drawable("<1/2 (50%)?> -'-:._[]"));
        assert!(!Alphabet::Heavy.is_drawable("a & b"));
        assert_eq!(width("A A"), 6 + 1 + 4 + 6);
        let lines = wrapped("ONE TWO THREE", width("ONE TWO"));
        assert_eq!(lines, ["ONE TWO", "THREE"]);
        assert_eq!(wrapped("  ", 10), Vec::<String>::new());
    }

    #[test]
    fn a_table_s_columns_stay_in_line_whatever_is_in_them() {
        let width = |text| in_columns(text)[0].len();
        assert_eq!(width("1 - I"), width("8 O 8"));
        assert_eq!(width("8"), super::width("8"));
    }

    #[test]
    fn both_alphabets_have_the_same_characters_and_even_rows() {
        let keys = |alphabet: Alphabet| -> Vec<char> {
            let mut keys: Vec<_> = alphabet
                .source()
                .lines()
                .map(|line| line.as_bytes()[0] as char)
                .collect();
            keys.sort_unstable();
            keys
        };
        assert_eq!(keys(Alphabet::Heavy), keys(Alphabet::Print));
        for alphabet in [Alphabet::Heavy, Alphabet::Print] {
            for key in keys(alphabet) {
                let rows: Vec<_> = alphabet.glyph(key).unwrap().collect();
                assert_eq!(rows.len(), HEIGHT, "{alphabet:?} {key}");
                assert!(
                    rows.iter().all(|row| row.len() == rows[0].len()),
                    "{alphabet:?} {key}"
                );
            }
        }
        assert_eq!(Alphabet::Print.width("A A"), 3 + 1 + 3 + 3);
    }

    #[test]
    fn each_good_has_an_icon_as_tall_as_a_letter() {
        for index in 0..4 {
            let icon = icon(index);
            assert_eq!(icon.len(), HEIGHT, "{index}");
            assert!(icon.iter().all(|row| row.len() == icon[0].len()));
            assert!(icon.concat().contains(INK));
        }
        let line = joined([inked(rows("1"), '1'), Vec::new(), icon(0)]);
        assert_eq!(line[0], format!("..11...{}", icon(0)[0]));
    }
}
