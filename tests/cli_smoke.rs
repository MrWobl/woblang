use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn woblang_bin() -> PathBuf {
    if let Some(p) = option_env!("CARGO_BIN_EXE_woblang") {
        return PathBuf::from(p);
    }
    // Fallback for local runs
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("target");
    p.push("debug");
    p.push(if cfg!(windows) {
        "woblang.exe"
    } else {
        "woblang"
    });
    p
}

fn run_file(path: &str) -> std::process::Output {
    Command::new(woblang_bin())
        .arg(path)
        .output()
        .expect("failed to run woblang binary")
}

fn run_args(args: &[&str]) -> std::process::Output {
    Command::new(woblang_bin())
        .args(args)
        .output()
        .expect("failed to run woblang binary")
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

#[test]
fn hello_example_runs() {
    let out = run_file("examples/hello.wbl");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        normalize_newlines(&String::from_utf8_lossy(&out.stdout)),
        "Hello, Woblang!\n"
    );
}

#[test]
fn math_example_runs() {
    let out = run_file("examples/math.wbl");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        normalize_newlines(&String::from_utf8_lossy(&out.stdout)),
        "30\n14\n20\n"
    );
}

#[test]
fn fib_example_runs() {
    let out = run_file("examples/fib.wbl");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        normalize_newlines(&String::from_utf8_lossy(&out.stdout)),
        "55\n"
    );
}

#[test]
fn can_run_temp_script_with_while_and_if() {
    let mut dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    dir.push(format!("woblang_test_{}.wbl", nanos));
    let script = r#"
x = 0
i = 0
while i < 5 {
    x = x + i
    i = i + 1
}
if x == 10 {
    print "ok"
} else {
    print "bad"
}
"#;
    fs::write(&dir, script).expect("write temp script");
    let out = run_file(dir.to_str().unwrap());
    let _ = fs::remove_file(&dir);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        normalize_newlines(&String::from_utf8_lossy(&out.stdout)),
        "ok\n"
    );
}

#[test]
fn syntax_error_is_reported() {
    let mut dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    dir.push(format!("woblang_bad_{}.wbl", nanos));
    fs::write(&dir, "if 1 {\n").expect("write temp script");
    let out = run_file(dir.to_str().unwrap());
    let _ = fs::remove_file(&dir);
    assert!(!out.status.success());
    let stderr = normalize_newlines(&String::from_utf8_lossy(&out.stderr));
    assert!(stderr.contains("Expected"), "stderr was: {}", stderr);
}

#[test]
fn tokens_command_works() {
    let out = run_args(&["--tokens", "examples/math.wbl"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = normalize_newlines(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("IDENT"));
    assert!(stdout.contains("NUMBER"));
}

#[test]
fn comments_and_break_continue_work() {
    let mut dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    dir.push(format!("woblang_bc_{}.wbl", nanos));
    let script = r#"
// comment style
i = 0
while i < 10 {
    i = i + 1
    if i == 3 { continue } # hash comment
    if i == 6 { break }
    print i
}
"#;
    fs::write(&dir, script).expect("write temp script");
    let out = run_file(dir.to_str().unwrap());
    let _ = fs::remove_file(&dir);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        normalize_newlines(&String::from_utf8_lossy(&out.stdout)),
        "1\n2\n4\n5\n"
    );
}

#[test]
fn version_command_works() {
    let out = run_args(&["--version"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = normalize_newlines(&String::from_utf8_lossy(&out.stdout));
    assert!(stdout.contains("woblang "));
}
