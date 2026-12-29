use std::path::Path;

pub fn readable(words: &[String]) -> String {
    words
        .iter()
        .map(|word| quoted(word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quoted(word: &str) -> String {
    let is_plain = !word.is_empty()
        && word
            .chars()
            .all(|character| character.is_alphanumeric() || "-_=+:,./@%~".contains(character));
    if is_plain && !word.chars().any(is_hidden) {
        return word.to_owned();
    }
    let mut shown = String::from("'");
    for character in word.chars() {
        match character {
            '\'' => shown.push_str(r"'\''"),
            hidden if is_hidden(hidden) => shown.extend(hidden.escape_unicode()),
            character => shown.push(character),
        }
    }
    shown.push('\'');
    shown
}

pub(crate) fn is_hidden(character: char) -> bool {
    character.is_control()
        || (character.is_whitespace() && character != ' ')
        || matches!(
            u32::from(character),
            0xAD | 0x34F
                | 0x61C
                | 0x115F..=0x1160
                | 0x17B4..=0x17B5
                | 0x180B..=0x180F
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x2800
                | 0x3164
                | 0xFE00..=0xFE0F
                | 0xFEFF
                | 0xFFA0
                | 0xFFF0..=0xFFFB
                | 0xE0000..=0xE0FFF
        )
}

pub fn is_bare_name(program: &Path) -> bool {
    program.components().count() == 1
        && program
            .to_str()
            .is_some_and(|name| !name.contains(['/', '\0']) && !name.contains(char::is_whitespace))
        && program.file_name().is_some()
}
