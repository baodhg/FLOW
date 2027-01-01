use super::*;

impl Desk {
    fn lines(&self, session: u64) -> Vec<(usize, String)> {
        let files = self.diff(session).files.into_iter();
        files.flat_map(|file| file.added).collect()
    }

    fn person(&self, path: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.root.join(path)).unwrap();
        let [old, new] = [old, new].map(|line| format!("{line}\n"));
        self.write(path, &text.replacen(&old, &new, 1));
    }

    fn squash(&self, branch: &str) {
        self.git(&["merge", "-q", "--squash", branch]);
        self.git(&["commit", "-qm", "squashed"]);
    }
}

fn two_sessions() -> (Desk, [Recorder; 2]) {
    let desk = Desk::repo(&[("app", APP), ("api", APP)]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "2", "A1");
    desk.commit();
    desk.change(&mut two, "app", "7", "B2");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    (desk, [one, two])
}

fn kept(desk: &Desk) {
    assert_eq!(desk.added(1), [file("app", &[(2, "A1")])]);
    assert_eq!(desk.added(2), [file("app", &[(7, "B2")])]);
    assert_eq!(desk.diff(1).files[0].removed, [row(2, "2")]);
    assert_eq!(desk.diff(1).files[0].others, [2]);
}

#[test]
fn squash_nhánh_có_hai_phiên_vẫn_giữ_tác_giả_từng_dòng() {
    let (desk, _sessions) = two_sessions();
    assert!(desk.lines(1).is_empty());
    desk.squash("feat/a");
    kept(&desk);
    desk.git(&["branch", "-qD", "feat/a"]);
    kept(&desk);
}

#[test]
fn nhánh_xoá_ngay_sau_khi_squash_vẫn_tìm_được_commit_cuối() {
    let (desk, _sessions) = two_sessions();
    desk.squash("feat/a");
    desk.git(&["branch", "-qD", "feat/a"]);
    kept(&desk);
}

#[test]
fn squash_khi_nhánh_nhận_đã_có_phiên_khác_sửa_tiếp_vẫn_đúng_dòng() {
    let desk = Desk::repo(&[("app", APP), ("api", APP)]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "2", "A1");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut two, "app", "8", "B2");
    desk.commit();
    desk.squash("feat/a");
    assert_eq!(desk.added(1), [file("app", &[(2, "A1")])]);
    assert_eq!(desk.added(2), [file("app", &[(8, "B2")])]);
}

#[test]
fn cherry_pick_chỉ_mang_theo_dòng_của_commit_được_chọn() {
    let (desk, _sessions) = two_sessions();
    desk.person("app", "8", "người");
    desk.commit();
    desk.git(&["cherry-pick", "feat/a~1"]);
    assert_eq!(desk.lines(1), [row(2, "A1")]);
    assert!(desk.lines(2).is_empty());
}

#[test]
fn nhánh_làm_tiếp_sau_khi_squash_vẫn_giữ_phần_đã_vào() {
    let (desk, [mut one, _two]) = two_sessions();
    desk.squash("feat/a");
    desk.git(&["switch", "-q", "feat/a"]);
    desk.change(&mut one, "api", "3", "sau");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    assert_eq!(desk.lines(1), [row(2, "A1")]);
    assert_eq!(desk.lines(2), [row(7, "B2")]);
}

#[test]
fn xung_đột_đã_sửa_tay_thì_dòng_để_là_chưa_rõ() {
    let desk = Desk::repo(&[("app", APP)]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "2", "A1");
    desk.change(&mut one, "app", "4", "A1 bốn");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut two, "app", "8", "B2");
    desk.write("app", &APP.replace('8', "B2").replace('2', "A1"));
    desk.person("app", "4", "bốn sửa tay");
    desk.commit();
    assert!(desk.lines(1).is_empty(), "{:?}", desk.lines(1));
    assert!(desk.diff(2).files[0].outside > 0);
}

#[test]
fn dòng_giống_hệt_của_người_khác_không_được_gán_cho_phiên() {
    let desk = Desk::repo(&[("app", APP)]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "2", "A1");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut two, "app", "8", "B2");
    desk.person("app", "2", "A1");
    desk.commit();
    assert!(desk.lines(1).is_empty(), "{:?}", desk.lines(1));
}

#[test]
fn bản_vá_giống_hệt_nhưng_của_tác_giả_khác_để_là_chưa_rõ() {
    let desk = Desk::repo(&[("app", APP), ("api", APP)]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "2", "A1");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut two, "app", "8", "B2");
    desk.commit();
    desk.person("app", "2", "A1");
    desk.git(&["add", "."]);
    desk.git(&[
        "commit",
        "-qm",
        "same",
        "--author",
        "someone <other@example.invalid>",
    ]);
    assert!(desk.lines(1).is_empty(), "{:?}", desk.lines(1));
}

#[test]
fn dòng_trùng_nằm_ngoài_bản_vá_đã_squash_không_được_gán() {
    let desk = Desk::repo(&[("app", "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n")]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "b", "A1");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut two, "app", "l", "B2");
    desk.person("app", "h", "A1");
    desk.commit();
    desk.squash("feat/a");
    assert_eq!(desk.lines(1), [row(2, "A1")]);
}

#[test]
fn người_khác_làm_y_hệt_phần_chưa_cherry_pick_thì_không_gán_cho_phiên() {
    let desk = Desk::repo(&[("app", "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n")]);
    let [mut one, mut two] = [1, 2].map(|id| desk.claude(id));
    desk.change(&mut one, "app", "b", "A1");
    desk.commit();
    desk.change(&mut two, "app", "h", "B2");
    desk.commit();
    desk.git(&["switch", "-q", "main"]);
    desk.change(&mut desk.claude(3), "app", "l", "C3");
    desk.person("app", "h", "B2");
    desk.commit();
    desk.git(&["cherry-pick", "feat/a~1"]);
    assert_eq!(desk.lines(1), [row(2, "A1")]);
    let files = desk.diff(2).files;
    let credited = files
        .iter()
        .map(|file| file.added_total + file.removed_total);
    assert_eq!(credited.sum::<usize>(), 0);
}
