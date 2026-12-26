//! Small PDFs that take far too much: each one ends with a message, whatever it does to the program.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const MASK: &str = "/Type /XObject /Subtype /Image /ImageMask true /BitsPerComponent 1";

/// A PDF of one page with this content, and an object `/I` for it to show.
fn pdf(name: &str, packing: &str, content: &[u8], (entries, data): (&str, &str)) -> PathBuf {
    let stream = |entries: &str, data: &[u8]| {
        let head = format!("<< {entries} /Length {} >>\nstream\n", data.len());
        [head.as_bytes(), data, b"\nendstream"].concat()
    };
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R
        /Resources << /XObject << /I 5 0 R >> >> >>";
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        page.into(),
        stream(packing, content),
        stream(entries, data.as_bytes()),
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut places = String::new();
    for (i, object) in objects.iter().enumerate() {
        places += &format!("{:010} 00000 n \n", bytes.len());
        bytes.extend([format!("{} 0 obj\n", i + 1).as_bytes(), object, b"\nendobj\n"].concat());
    }
    let start = bytes.len();
    let end = format!(
        "xref\n0 6\n0000000000 65535 f \n{places}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    );
    bytes.extend(end.bytes());
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).expect("the folder for tests is there");
    path
}

/// A page with so many small boxes that it takes minutes to compare.
fn boxes(name: &str) -> PathBuf {
    let boxes: String = (0..300_000).map(|i| format!("{} {} 1 1 re f\n", i % 599, i / 599)).collect();
    pdf(name, "", boxes.as_bytes(), (MASK, ""))
}

fn compare(file: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_difftych"));
    let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases/M19/after.pdf");
    command.arg("compare").args([file, &other]).args(arguments);
    command
}

/// The message on standard error.
fn failure(output: &Output) -> String {
    let message = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{message}");
    assert!(output.stdout.is_empty());
    message
}

#[test]
fn a_page_that_takes_too_long_ends_at_the_time_limit() {
    let file = boxes("boxes.pdf");
    let message = failure(&compare(&file, &["--time-limit", "1"]).output().unwrap());
    assert!(message.contains("boxes.pdf") && message.contains("--time-limit"), "{message}");
}

#[test]
fn a_small_file_that_unpacks_to_much_ends_at_the_memory_limit() {
    // Each two bytes stand for 128 spaces: 256 MB of them.
    let file = pdf("spaces.pdf", "/Filter /RunLengthDecode", &b"\x81 ".repeat(2_000_000), (MASK, ""));
    let message = failure(&compare(&file, &["--memory-limit", "100"]).output().unwrap());
    assert!(message.contains("spaces.pdf") && message.contains("--memory-limit"), "{message}");
}

/// No system gives so much memory, and then the process that asked for it is ended at once.
#[test]
fn a_file_that_breaks_the_program_gives_a_message_too() {
    let image = format!("{MASK} /Width 2000000000 /Height 2000000000");
    let file = pdf("image.pdf", "", b"/I Do", (&image, "0"));
    let message = failure(&compare(&file, &[]).output().unwrap());
    assert!(message.contains("difftych: the work broke off"), "{message}");
}

#[test]
fn a_limit_of_nothing_is_wrong_usage() {
    for limit in ["--time-limit", "--memory-limit"] {
        for value in ["0", "-1", "much"] {
            let output = compare(Path::new("any.pdf"), &[&format!("{limit}={value}")]).output().unwrap();
            assert_eq!(output.status.code(), Some(2), "{limit} {value}");
            assert!(output.stdout.is_empty());
        }
    }
}

/// The work goes on in a process of its own. It holds standard output too, so that ends with it.
#[cfg(unix)]
#[test]
fn nothing_goes_on_when_the_caller_ends_the_program() {
    let mut program = compare(&boxes("ended.pdf"), &[]).stdout(Stdio::piped()).spawn().unwrap();
    let mut output = program.stdout.take().unwrap();
    let (send, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = output.read_to_end(&mut Vec::new());
        let _ = send.send(());
    });
    assert!(ended.recv_timeout(Duration::from_secs(2)).is_err(), "it still works");
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(ended.recv_timeout(Duration::from_secs(30)).is_ok(), "it ended with the program");
}
