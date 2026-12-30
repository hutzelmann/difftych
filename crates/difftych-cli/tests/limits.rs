//! Small PDFs that take far too much: each one ends with a message, whatever it does to the program.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long to wait for what comes much sooner, unless the program is broken. No test that passes
/// takes so long.
const FOREVER: Duration = Duration::from_secs(60);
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

/// A page that shows a form of so many steps 32 times. It takes much time and little memory.
fn long_page(name: &str, steps: usize) -> PathBuf {
    let form = "/Type /XObject /Subtype /Form /BBox [0 0 600 800]";
    pdf(name, "", &b"/I Do ".repeat(32), (form, &"0 g\n".repeat(steps)))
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

/// How much a computer does within the limit is not known, so the page grows until it is too much.
/// Shortly before, the time can run out at the other PDF, and then the message names that one.
#[test]
fn a_page_that_takes_too_long_ends_at_the_time_limit() {
    let mut steps = 1 << 16;
    loop {
        let file = long_page("long.pdf", steps);
        let start = Instant::now();
        let output = compare(&file, &["--time-limit", "1"]).output().unwrap();
        if output.status.success() {
            assert!(start.elapsed() < FOREVER, "the limit does not end the work");
        } else {
            let message = failure(&output);
            assert!(message.contains("more than 1 s") && message.contains("--time-limit"), "{message}");
            if message.contains("long.pdf") {
                break;
            }
        }
        steps *= 2;
    }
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
/// It reads a PDF whose end never comes, so it cannot be done before, on any computer.
#[cfg(unix)]
#[test]
fn nothing_goes_on_when_the_caller_ends_the_program() {
    use std::io::Write as _;
    use std::sync::mpsc;

    let mut command = compare(Path::new("/dev/stdin"), &[]);
    let mut program = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut input = program.stdin.take().unwrap();
    let mut output = program.stdout.take().unwrap();
    let (send, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = output.read_to_end(&mut Vec::new());
        let _ = send.send(());
    });
    // A pipe holds far less, so once all is written the work has begun.
    input.write_all(&vec![b' '; 1 << 22]).unwrap();
    assert!(ended.try_recv().is_err(), "it still works");
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(ended.recv_timeout(FOREVER).is_ok(), "it ended with the program");
    // Until here the PDF had no end.
    drop(input);
}

/// The same with a PDF that takes many seconds, so that it runs where `/dev/stdin` is no file. Whoever
/// works on without the caller writes an answer in the end.
#[test]
fn no_answer_comes_when_the_caller_ended_the_program() {
    let file = long_page("left.pdf", 1 << 21);
    let mut program = compare(&file, &["--time-limit", "600"]).stdout(Stdio::piped()).spawn().unwrap();
    // Until the work has begun. If this is too short, nothing is proven, but nothing fails either.
    std::thread::sleep(Duration::from_secs(1));
    program.kill().unwrap();
    program.wait().unwrap();
    let mut answer = Vec::new();
    program.stdout.take().unwrap().read_to_end(&mut answer).unwrap();
    assert!(answer.is_empty(), "the work went on");
}
