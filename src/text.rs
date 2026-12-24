use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

const STOP_WORDS: &[&str] = &[
    "va", "la", "cua", "cho", "co", "khong", "mot", "nhung", "cac", "thi", "de", "o", "voi",
    "trong", "khi", "da", "se", "duoc", "nay", "nen", "roi", "nao", "the", "a", "an", "and", "or",
    "of", "to", "in", "on", "for", "is", "be", "it", "with", "by", "at", "as", "how", "where",
    "what",
];

pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            other => other,
        })
        .collect()
}

pub fn terms(text: &str) -> Vec<String> {
    let folded = fold(text);
    let mut out = Vec::new();
    for word in folded.split(|c: char| !c.is_alphanumeric() && c != '_') {
        let pieces = identifier_pieces(word);
        if pieces.len() > 1 {
            out.push(pieces.concat());
        }
        out.extend(pieces.into_iter().map(stem));
    }
    out
}

fn stem(word: String) -> String {
    if !word.is_ascii() {
        return word;
    }
    let mut root = word.as_str();
    if !root.ends_with("ss") {
        root = without_suffix(root, "s", 3);
    }
    for suffix in ["ed", "ing"] {
        root = without_suffix(root, suffix, 4);
    }
    without_suffix(root, "e", 4).to_owned()
}

fn without_suffix<'a>(word: &'a str, suffix: &str, shortest: usize) -> &'a str {
    word.strip_suffix(suffix)
        .filter(|rest| rest.len() >= shortest)
        .unwrap_or(word)
}

pub fn query_terms(text: &str) -> Vec<String> {
    let mut unique = Vec::new();
    for term in terms(text) {
        if !unique.contains(&term) {
            unique.push(term);
        }
    }
    let meaningful: Vec<String> = unique
        .iter()
        .filter(|term| !STOP_WORDS.contains(&term.as_str()))
        .cloned()
        .collect();
    if meaningful.is_empty() {
        unique
    } else {
        meaningful
    }
}

pub fn estimate_tokens(text: &str) -> usize {
    text.len().div_ceil(3)
}

pub(crate) fn identifier_pieces(word: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for part in word.split('_').filter(|part| !part.is_empty()) {
        let chars: Vec<char> = part.chars().collect();
        let mut start = 0;
        for at in 1..chars.len() {
            let after_lower = chars[at].is_uppercase() && !chars[at - 1].is_uppercase();
            let acronym_end = chars[at].is_uppercase()
                && chars[at - 1].is_uppercase()
                && chars.get(at + 1).is_some_and(|c| c.is_lowercase());
            if after_lower || acronym_end {
                pieces.push(lowercase(&chars[start..at]));
                start = at;
            }
        }
        pieces.push(lowercase(&chars[start..]));
    }
    pieces
}

fn lowercase(chars: &[char]) -> String {
    chars.iter().flat_map(|c| c.to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tách_định_danh_camel_snake_và_viết_tắt() {
        assert_eq!(terms("refreshToken"), ["refreshtoken", "refresh", "token"]);
        assert_eq!(terms("refresh_token"), ["refreshtoken", "refresh", "token"]);
        assert_eq!(terms("HTTPServer"), ["httpserver", "http", "server"]);
    }

    #[test]
    fn các_dạng_của_một_từ_tiếng_anh_khớp_nhau() {
        for word in ["requires", "required", "requiring", "Require"] {
            assert_eq!(terms(word), terms("require"), "{word}");
        }
        assert_eq!(terms("agents"), terms("agent"));
        assert_ne!(terms("class"), terms("clas"));
        assert_eq!(terms("string"), ["string"]);
    }

    #[test]
    fn tiếng_việt_có_dấu_và_không_dấu_khớp_nhau() {
        assert_eq!(terms("Đổi mật khẩu"), terms("doi mat khau"));
        assert_eq!(terms("đổi"), terms("đo\u{0309}\u{0302}i"));
    }

    #[test]
    fn truy_vấn_bỏ_từ_nối_nhưng_không_bao_giờ_rỗng() {
        assert_eq!(query_terms("lỗi của token"), ["loi", "token"]);
        assert_eq!(query_terms("the"), ["the"]);
    }
}
