use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn woblang_bin() -> PathBuf {
    // Optional override for environments where the freshly linked debug binary
    // is briefly locked by antivirus/indexing services (e.g. Windows).
    if let Ok(p) = std::env::var("WOBLANG_TEST_BIN") {
        return PathBuf::from(p);
    }
    if let Some(p) = option_env!("CARGO_BIN_EXE_woblang") {
        return PathBuf::from(p);
    }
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

fn run_args(args: &[&str]) -> std::process::Output {
    let bin = woblang_bin();
    for attempt in 0..50 {
        match Command::new(&bin).args(args).output() {
            Ok(out) => return out,
            Err(e)
                if (e.kind() == std::io::ErrorKind::PermissionDenied
                    || e.raw_os_error() == Some(32))
                    && attempt < 49 =>
            {
                // On Windows the freshly linked test binary can be briefly locked
                // by antivirus/indexing services.
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => panic!("failed to run woblang binary: {:?}", e),
        }
    }
    unreachable!()
}

fn run_file(path: &str) -> std::process::Output {
    run_args(&[path])
}

fn run_source(source: &str) -> std::process::Output {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("woblang_v02_{}.wbl", nanos));
    fs::write(&path, source).expect("write temp script");
    let out = run_file(path.to_str().unwrap());
    let _ = fs::remove_file(&path);
    out
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

fn assert_ok(out: &std::process::Output) {
    assert!(out.status.success(), "stderr: {}", stderr(out));
}

#[test]
fn hello_example_runs() {
    let out = run_file("examples/hello.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "Hello, Woblang!\n");
}

#[test]
fn math_example_runs() {
    let out = run_file("examples/math.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "30\n14\n20\n");
}

#[test]
fn fib_example_runs() {
    let out = run_file("examples/fib.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "55\n");
}

#[test]
fn can_run_temp_script_with_while_and_if() {
    let out = run_source(
        r#"
x = 0
i = 0
while i < 5 {
    x = x + i
    i = i + 1
}
if x == 10 {
    say "ok"
} else {
    say "bad"
}
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "ok\n");
}

#[test]
fn comments_and_break_continue_work() {
    let out = run_source(
        r#"
* комментарий
i = 0  * комментарий после строки
while i < 10 {
    i = i + 1
    if i == 3 { continue }
    if i == 6 { break }
    say i
}
*
многострочный
комментарий
*
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "1\n2\n4\n5\n");
}

#[test]
fn string_interpolation_works() {
    let out = run_source(
        r#"
name = "Мир"
say "Привет, {name}!"
say "sum = {1 + 2}"
say "literal \{name\}"
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "Привет, Мир!\nsum = 3\nliteral {name}\n");
}

#[test]
fn dicts_and_dot_access_work() {
    let out = run_source(
        r#"
user = { name: "Саша", age: 15 }
user.age = 16
say user.name
say user.age
say user["name"]
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "Саша\n16\nСаша\n");
}

#[test]
fn pipeline_push_and_pop_work() {
    let out = run_source(
        r#"
nums = [3, 1, 2]
nums << 4
n = nums |> sort |> len
say n
v = nums >>
say v
say nums
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "4\n4\n[3, 1, 2]\n");
}

#[test]
fn cast_works() {
    let out = run_source(
        r#"
n = "42" as num
say n + 1
s = n as string
say s
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "43\n42\n");
}

#[test]
fn function_declaration_uses_do() {
    let out = run_source(
        r#"
do add(a, b) {
    return a + b
}
say add(2, 3)
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "5\n");
}

#[test]
fn use_imports_work() {
    let out = run_source(
        r#"
use http
use json >> parse
say "ok"
"#,
    );
    assert_ok(&out);
    assert_eq!(stdout(&out), "ok\n");

    let bad = run_source(
        r#"
use json >> parse
x = parse("data")
"#,
    );
    assert!(!bad.status.success());
    assert!(
        stderr(&bad).contains("json.parse"),
        "stderr: {}",
        stderr(&bad)
    );

    let bad_module = run_source(
        r#"
use http
x = http.get()
"#,
    );
    assert!(!bad_module.status.success());
    assert!(
        stderr(&bad_module).contains("stub"),
        "stderr: {}",
        stderr(&bad_module)
    );
}

#[test]
fn old_v01_syntax_is_rejected() {
    let print_script = run_source("print \"x\"\n");
    assert!(!print_script.status.success());

    let hash_comment = run_source("# old comment\nsay \"x\"\n");
    assert!(!hash_comment.status.success());
    assert!(
        stderr(&hash_comment).contains("use '*'"),
        "stderr: {}",
        stderr(&hash_comment)
    );

    let slash_comment = run_source("// old comment\nsay \"x\"\n");
    assert!(!slash_comment.status.success());

    for old in [
        "print(\"x\")\n",
        "input()\n",
        "def f() {}\n",
        "import json\n",
        "str(1)\n",
        "num(\"1\")\n",
        "push([], 1)\n",
    ] {
        let out = run_source(old);
        assert!(!out.status.success(), "accepted old syntax: {}", old);
    }

    let def_script = run_source("def = 1\nsay def\n");
    assert_ok(&def_script); // `def` is now just an ordinary identifier
}

#[test]
fn syntax_error_is_reported() {
    let out = run_source("if 1 {\n");
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("Expected"),
        "stderr: {}",
        stderr(&out)
    );
}

#[test]
fn tokens_check_and_ast_commands_work() {
    let out = run_args(&["--tokens", "examples/math.wbl"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("IDENT"));
    assert!(stdout(&out).contains("NUMBER"));

    let out = run_args(&["--check", "examples/math.wbl"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("OK"));

    let out = run_args(&["--ast", "examples/math.wbl"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("Say"));

    let out = run_args(&["--tokens", "examples/comments.wbl"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("COMMENT"));
}

#[test]
fn version_command_works() {
    let out = run_args(&["--version"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("woblang "));
}

#[test]
fn soft_errors_work() {
    let out = run_source(
        r#"
x = "42" as num?
say x
y = "nope" as num?
say y
bad = (1 / 0)?
say bad
name ?= "default"
say name
name ?= "other"
say name
z ?= 10
say z
z ?= 20
say z
nums = [1, 2]
say nums[10]?
"#,
    );
    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "42\nnil\nnil\ndefault\ndefault\n10\n10\nnil\n"
    );
}

#[test]
fn random_test_example_runs() {
    let out = run_file("examples/random_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "random ok: true\ndamage ok: true\n");
}

#[test]
fn file_test_example_runs() {
    let out = run_file("examples/file_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "game started\n");
}

#[test]
fn math_test_example_runs() {
    let out = run_file("examples/math_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "5\n3\n7\n3\n4\n4\n");
}

#[test]
fn string_test_example_runs() {
    let out = run_file("examples/string_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "[a, b, c]\na,b\nherro\ntrue\n");
}

#[test]
fn util_test_example_runs() {
    let out = run_file("examples/util_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "number\nstring\nlist\ndict\n[a, b]\n[1, 2]\n");
}

#[test]
fn json_test_example_runs() {
    let out = run_file("examples/json_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "true\nСаша\n100\nСаша\n");
}

#[test]
fn functional_test_example_runs() {
    let out = run_file("examples/functional_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "[2, 4, 6]\n[3, 4]\n6\n");
}

#[test]
fn time_test_example_runs() {
    let out = run_file("examples/time_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "number\n0\ntrue\ntrue\n");
}

#[test]
fn esp32_test_example_runs() {
    let out = run_file("examples/esp32_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "=== esp32 module ===\n1\ntrue\n");
}

#[test]
fn ai_test_example_runs() {
    let out = run_file("examples/ai_test.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "=== ai ===\ntrue\n");
}

#[test]
fn v06_builtins_example_runs() {
    let out = run_file("examples/v06_builtins.wbl");
    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "[0, 1, 2]\n[2, 3, 4, 5]\n[6, 4, 2]\n4\n256\n10\ntrue\ntrue\ncba\n10\n[3, 2, 1]\n0\nnil\ntrue\n"
    );
}

#[test]
fn args_and_env_work() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("woblang_args_{}.wbl", nanos));
    fs::write(&path, "say args()\nsay env(\"WOBLANG_TEST_VAR\")\n").expect("write temp script");
    let out = run_args(&[path.to_str().unwrap(), "alpha", "beta"]);
    let _ = fs::remove_file(&path);
    assert_ok(&out);
    assert_eq!(stdout(&out), "[alpha, beta]\nnil\n");
}

#[test]
fn assert_failure_reports_error() {
    let out = run_source("assert(1 == 2, \"boom\")\n");
    assert!(!out.status.success());
    assert!(stderr(&out).contains("boom"), "stderr: {}", stderr(&out));
}

#[test]
fn exit_native_sets_code() {
    let out = run_source("exit(7)\n");
    assert_eq!(out.status.code(), Some(7));
}

#[test]
fn v1_stdlib_modules_work() {
    let out = run_file("examples/v1_stdlib.wbl");
    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "4\n256\n10\nWOB\ntrue\n[3, 2, 1]\n10\ntrue\nfallback\ntrue\nnumber\ntrue\n4\n"
    );
}

#[test]
fn v1_try_catch_throw_work() {
    let out = run_file("examples/v1_errors.wbl");
    assert_ok(&out);
    assert_eq!(
        stdout(&out),
        "caught: something broke\ndiv: caught\nassert: caught\nafter\n"
    );
}

#[test]
fn v1_file_module_imports_work() {
    let out = run_file("examples/v1_import.wbl");
    assert_ok(&out);
    assert_eq!(stdout(&out), "25\n3\nhi bo\n16\n");
}

#[test]
fn v1_try_without_error_skips_catch() {
    let out = run_source("try {\n  say \"ok\"\n} catch e {\n  say \"bad\"\n}\n");
    assert_ok(&out);
    assert_eq!(stdout(&out), "ok\n");
}

#[test]
fn v1_soft_error_semantics_unchanged() {
    let out = run_source("x = (1 / 0)?\nsay x\n");
    assert_ok(&out);
    assert_eq!(stdout(&out), "nil\n");
}

#[test]
fn read_prompt_with_cast_parses_value_not_prompt() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("woblang_read_cast_{}.wbl", nanos));
    fs::write(
        &path,
        "c = read(\"Назови градусы цельсия\") as num\nsay c + 1\n",
    )
    .expect("write temp script");
    let bin = woblang_bin();
    let mut child = std::process::Command::new(&bin)
        .arg(path.to_str().unwrap())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn woblang");
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"25\n")
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait woblang");
    let _ = fs::remove_file(&path);
    assert_ok(&out);
    assert!(stdout(&out).contains("26"), "stdout: {}", stdout(&out));
}
