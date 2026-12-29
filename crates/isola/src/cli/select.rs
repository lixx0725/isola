//! 公共候选列表。交互提示只写标准错误，管道环境由调用者提供可复制的编号。
use std::io::{self, IsTerminal, Write};
/// 结果为原列表索引。没有控制台时不读取管道。
pub(crate) fn choose(items: &[String]) -> Result<Option<usize>, String> {
    if items.is_empty() || !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Ok(None);
    }
    for (i, line) in items.iter().enumerate() {
        eprintln!("{:>2}  {}", i + 1, line);
    }
    let mut selected = 1;
    let mut typing = false;
    loop {
        eprint!("\r[Up/Down, number, Enter, Esc] {:>2}   ", selected);
        let _ = io::stderr().flush();
        let key = isola_platform::selection_key().map_err(|_| "Cannot read selection")?;
        match key {
            27 => {
                eprintln!();
                return Err("Cancelled".into());
            }
            13 => {
                eprintln!();
                return Ok(Some(selected - 1));
            }
            38 => {
                selected = if selected == 1 {
                    items.len()
                } else {
                    selected - 1
                }
            }
            40 => selected = selected % items.len() + 1,
            48..=57 | 96..=105 => {
                let d = usize::from(if key >= 96 { key - 96 } else { key - 48 });
                let n = if typing { selected * 10 + d } else { d };
                if (1..=items.len()).contains(&n) {
                    selected = n;
                    typing = true
                } else {
                    typing = false
                }
                continue;
            }
            _ => continue,
        }
        typing = false;
    }
}
