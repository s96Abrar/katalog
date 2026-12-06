use assert_cmd::Command;
use predicates::str::contains;

#[test]
fn help_exits_zero_and_mentions_group() {
    Command::cargo_bin("katalog")
        .unwrap()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--group"));
}

#[test]
fn no_args_exits_two() {
    Command::cargo_bin("katalog").unwrap().assert().code(2);
}
