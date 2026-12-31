//! 查询本程序的轮转日志与最近一次崩溃记录。
use std::{
    fs,
    io::{self, BufRead, BufReader, Seek, SeekFrom},
    path::Path,
};
/// 使用系统文件管理器。
pub(crate) fn open(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    std::process::Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(dir)
    .spawn()?;
    Ok(())
}
/// 级别越小越严重。
fn rank(s: &str) -> usize {
    ["error", "warn", "info", "debug", "trace"]
        .iter()
        .position(|x| x.eq_ignore_ascii_case(s))
        .unwrap_or(5)
}
/// 跟踪时保留字节位置，文件轮转后从头读取。
pub(super) fn run(dir: &Path, follow: bool, level: Option<&str>, show: bool) -> io::Result<String> {
    if show {
        open(dir)?;
        return Ok(String::new());
    }
    fs::create_dir_all(dir)?;
    let mut last = None;
    let mut pos = 0;
    let mut crash = None;
    let mut first = true;
    loop {
        let mut lines = std::collections::VecDeque::new();
        let path = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|f| f.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with("isola.") && s.ends_with(".log"))
            })
            .max();
        if let Some(p) = path {
            let mut f = fs::File::open(&p)?;
            if last.as_ref() != Some(&p) || f.metadata()?.len() < pos {
                pos = 0;
                last = Some(p);
            }
            f.seek(SeekFrom::Start(pos))?;
            let mut reader = BufReader::new(f);
            let mut bytes = Vec::new();
            loop {
                bytes.clear();
                let n = reader.read_until(b'\n', &mut bytes)?;
                if n == 0 || (follow && !bytes.ends_with(b"\n")) {
                    break;
                }
                pos += n as u64;
                let line = String::from_utf8_lossy(bytes.strip_suffix(b"\n").unwrap_or(&bytes));
                if level
                    .is_none_or(|s| rank(line.split_whitespace().nth(1).unwrap_or("")) <= rank(s))
                {
                    if first && lines.len() == 100 {
                        lines.pop_front();
                    }
                    lines.push_back(line.into_owned());
                }
            }
        }
        if let Ok(record) = fs::read_to_string(dir.join("crash.log"))
            && crash.as_ref() != Some(&record)
        {
            lines.push_back(record.clone());
            crash = Some(record);
        }
        let text = lines.into_iter().collect::<Vec<_>>().join("\n");
        if !follow {
            return Ok(text);
        }
        if !text.is_empty() {
            println!("{text}")
        }
        first = false;
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}
#[test]
fn filter_and_crash_are_independent() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("isola.2026.log"),
        "now DEBUG app\nnow WARN app\n",
    )
    .unwrap();
    fs::write(dir.path().join("crash.log"), "panic").unwrap();
    assert_eq!(
        run(dir.path(), false, Some("info"), false).unwrap(),
        "now WARN app\npanic"
    );
}
