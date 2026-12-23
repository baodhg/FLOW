#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, Instant};

use flow_local::process::run;

#[test]
fn dừng_chương_trình_treo_đúng_hạn() {
    let started = Instant::now();
    let limit = Duration::from_millis(200);
    let error = run(Path::new("/bin/sleep"), &["5"], Path::new("/"), limit).unwrap_err();
    assert!(error.to_string().contains("did not finish"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(3));
}
