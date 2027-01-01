//! Conservative offline typo fixer for English and Persian dictated text.
//! Word lists: hermitdave/FrequencyWords (CC BY-SA 4.0).
use std::{collections::HashMap, sync::OnceLock};

type Dict = HashMap<&'static str, u32>;

fn dict(persian: bool) -> &'static Dict {
    static EN: OnceLock<Dict> = OnceLock::new();
    static FA: OnceLock<Dict> = OnceLock::new();
    let (cell, src) = if persian {
        (&FA, include_str!("../assets/fa.txt"))
    } else {
        (&EN, include_str!("../assets/en.txt"))
    };
    cell.get_or_init(|| {
        src.lines()
            .filter_map(|l| l.split_once(' '))
            .filter_map(|(w, n)| Some((w, n.trim().parse().ok()?)))
            .collect()
    })
}

/// A replacement only for an unknown word with one clearly best neighbour.
fn fix_word(word: &str) -> Option<String> {
    let w: Vec<char> = word.chars().map(|c| match c { 'ي' => 'ی', 'ك' => 'ک', c => c }).collect();
    let persian = w.iter().all(|c| ('\u{0621}'..='\u{06CC}').contains(c) && !('\u{064B}'..='\u{065F}').contains(c));
    let english = w.iter().all(char::is_ascii_lowercase);
    if w.len() < 4 || !(persian || english) {
        return None; // short, capitalised, half-space or mixed words stay as they are
    }
    let d = dict(persian);
    let key: String = w.iter().collect();
    if d.contains_key(key.as_str()) {
        return None;
    }
    // Attached Persian endings (خوبست, کتابم) are correct even when unlisted.
    let endings = ["است", "ست", "ترین", "تر", "های", "ها", "مان", "تان", "شان", "ای", "یی", "ان", "م", "ت", "ش", "ی", "ه"];
    if persian && endings.iter().any(|e| key.strip_suffix(e).is_some_and(|stem| d.get(stem).is_some_and(|&n| n >= 200))) {
        return None;
    }
    let letters = if persian { "ابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهیآئ" } else { "abcdefghijklmnopqrstuvwxyz" };
    let (mut best, mut first, mut second) = (String::new(), 0u32, 0u32);
    let mut consider = |v: &[char]| {
        let s: String = v.iter().collect();
        if let Some(&n) = d.get(s.as_str()) {
            if s == best {
            } else if n > first {
                (second, first, best) = (first, n, s);
            } else if n > second {
                second = n;
            }
        }
    };
    for i in 0..=w.len() {
        for c in letters.chars() {
            let mut v = w.clone();
            v.insert(i, c);
            consider(&v);
            if i < w.len() {
                let mut v = w.clone();
                v[i] = c;
                consider(&v);
            }
        }
        if i < w.len() {
            let mut v = w.clone();
            v.remove(i);
            consider(&v);
        }
        if i + 1 < w.len() {
            let mut v = w.clone();
            v.swap(i, i + 1);
            consider(&v);
        }
    }
    (first >= 200 && first / 5 >= second).then_some(best)
}

/// Fixes each word and keeps spacing and punctuation unchanged.
pub fn fix(text: &str) -> String {
    let in_word = |c: char| c.is_alphabetic() || matches!(c, '\u{200C}' | '\'' | '’' | '\u{064B}'..='\u{065F}');
    let (mut out, mut word) = (String::new(), String::new());
    for c in text.chars().chain(['\0']) {
        if in_word(c) {
            word.push(c);
            continue;
        }
        out.push_str(&fix_word(&word).unwrap_or_else(|| word.clone()));
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn samples() {
        for s in [
            "I recieve teh mesage tommorow becuase of the langauge",
            "Ali uses HZflow and Rust, it's fine.",
            " our dictatoin app",
            "من میخواهم برنامح را امتحانن کنم",
            "کتاب‌هایم را می‌خوانم و دانشگاه خوبست",
            "هوا سردست و دفترم کوچکتره ولی مشکلی نیست",
        ] {
            println!("{s}  =>  {}", super::fix(s));
        }
    }
}
