use std::process::Command;

use godeye::models::{Report, Seed};

#[test]
fn fontconfig_is_available_for_plotters() {
    let output = Command::new("pkg-config")
        .args(["--exists", "fontconfig"])
        .output();
    let available = output
        .map(|result| result.status.success())
        .unwrap_or(false);
    assert!(
        available,
        "fontconfig не найден: yeslogic-fontconfig-sys упадёт при сборке. \
         Установите: sudo apt-get install -y libfontconfig1-dev pkg-config"
    );
    let version = Command::new("pkg-config")
        .args(["--modversion", "fontconfig"])
        .output()
        .expect("pkg-config должен быть доступен");
    println!(
        "fontconfig: {}",
        String::from_utf8_lossy(&version.stdout).trim()
    );
}

#[test]
fn graph_renders_with_system_fonts() {
    let report = Report::new(
        vec![Seed {
            kind: "name".to_string(),
            value: "Тест Тестов".to_string(),
            normalized: "тест тестов".to_string(),
        }],
        2,
    );
    let bytes = godeye::report::graph_png(&report, &report.candidates)
        .expect("рендер графа не должен падать");
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(bytes.len() > 1000);
}
