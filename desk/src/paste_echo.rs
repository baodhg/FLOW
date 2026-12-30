use std::iter::Peekable;
use std::str::Chars;

const COLLAPSED: &str = "[Pasted";
const PIECE: usize = 12;
const COMPARED: usize = 4000;

pub(crate) fn shows(output: &[u8], pasted: &str) -> bool {
    let drawn = visible(&String::from_utf8_lossy(output));
    let expected: Vec<char> = visible(pasted).chars().take(COMPARED).collect();
    let mut pieces = expected
        .chunks(PIECE)
        .filter(|piece| piece.len() == PIECE || expected.len() < PIECE);
    drawn.contains(COLLAPSED) || pieces.any(|piece| drawn.contains(&String::from_iter(piece)))
}

pub(crate) const READY: &[u8] = b"\x1b]9001;FLOW-PasteReady\x1b\\";

pub(crate) fn complete(output: &[u8], pasted: &str) -> bool {
    let Some(text) = pasted
        .strip_prefix("\x1b[200~")
        .and_then(|s| s.strip_suffix("\x1b[201~"))
    else {
        return false;
    };
    !text.is_empty() && output.strip_suffix(READY) == Some(text.as_bytes())
}

fn visible(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text.chars().peekable();
    while let Some(character) = rest.next() {
        if character == '\u{1b}' {
            skip_sequence(&mut rest);
        } else if !character.is_control() && !character.is_whitespace() {
            shown.push(character);
        }
    }
    shown
}

fn skip_sequence(rest: &mut Peekable<Chars<'_>>) {
    match rest.next() {
        Some('[') => {
            rest.find(|character| ('@'..='~').contains(character));
        }
        Some(']' | 'P' | '_' | '^') => {
            while let Some(character) = rest.next() {
                if character == '\u{7}' {
                    return;
                }
                if character == '\u{1b}' {
                    rest.next_if_eq(&'\\');
                    return;
                }
            }
        }
        Some(' '..='/') => {
            rest.next();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{complete, shows};

    const TASK: &str =
        "\u{1b}[200~Edit shop.py so price() returns n * 3.\n\nThen reply DONE.\u{1b}[201~";

    #[test]
    fn nhận_ra_nội_dung_dán_dù_bị_tách_dòng_tô_màu_và_dời_con_trỏ() {
        let drawn = "\u{1b}]0;agent\u{7}\u{1b}[2m>\u{1b}[0m Edit\u{1b}[1Cshop.py\u{1b}[1Cso\r\n  \u{1b}[1mprice() returns\u{1b}(B n * 3.";
        assert!(shows(drawn.as_bytes(), TASK));
        assert!(shows("> sửa giá".as_bytes(), "sửa giá"));
        assert!(shows(b"\x1b[7m>\x1b[0m ok", "ok"));
    }

    #[test]
    fn nhận_ra_nhãn_thu_gọn_của_nội_dung_dài() {
        for drawn in [
            "[Pasted text #1 +9 lines]",
            "[Pasted Content 46178 chars]",
            "[Pasted\u{1b}[1C~12 lines]",
        ] {
            assert!(shows(drawn.as_bytes(), TASK), "{drawn}");
        }
    }

    #[test]
    fn hộp_hỏi_vẽ_lại_hoặc_im_lặng_thì_không_tính_là_đã_nhận() {
        let asking = "\u{1b}[?2026h Trust this folder?\r\n\u{1b}[1m> 1. Trust and continue\u{1b}[0m\r\n  2. Back";
        for drawn in ["", "\u{1b}[?2026h\u{1b}[39m\u{1b}[?2026l", asking] {
            assert!(!shows(drawn.as_bytes(), TASK), "{drawn:?}");
        }
        assert!(!shows(b"\x1b]0;Edit shop.py so price() returns\x07", TASK));
    }

    #[test]
    fn câu_hỏi_trùng_một_đoạn_và_nhãn_bất_kỳ_không_xác_nhận_đủ_nội_dung() {
        let accepted = [b"fix".as_slice(), super::READY].concat();
        assert!(complete(&accepted, "\x1b[200~fix\x1b[201~"));
        assert!(!complete(&accepted, "\x1b[200~fix more\x1b[201~"));
        for output in [
            "Confirm: Edit shop.py so?",
            "[Pasted unrelated]",
            "[Pasted text #1 +9 lines]",
        ] {
            assert!(!complete(output.as_bytes(), TASK));
        }
        assert!(!complete(
            b"Edit shop.py so price() returns n * 3.\r\n\r\nThen reply DONE.",
            TASK
        ));
    }
}
