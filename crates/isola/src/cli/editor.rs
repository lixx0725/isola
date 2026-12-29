//! 命令行仅解析输入形状，所有入口最终经过同一个候选快照校验。
use isola_components::config::{Editor, Setting};
use serde_json::{Value, json};
use std::io::{self, IsTerminal, Write};

/// 同一份描述用于 --info 和交互式提示。
pub(super) fn help(field: &Setting) -> String {
    let mut output = format!("{} · {}\n{}", field.key, field.title, field.description);
    if !field.aliases.is_empty() {
        output.push_str(&format!("\nAliases: {}", field.aliases.join(", ")))
    }
    match field.editor {
        Editor::Choice(values) => {
            for (i, v) in values.iter().enumerate() {
                output.push_str(&format!(
                    "\n{}. {}{} · {}",
                    i + 1,
                    v.name,
                    if v.number { " <n>" } else { "" },
                    v.label
                ));
            }
        }
        Editor::Toggle => output.push_str("\ntrue / false"),
        Editor::Duration => output.push_str("\n1ms .. 60s"),
        Editor::Text => {}
    }
    output
}
fn ask(prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
    eprint!("{prompt} > ");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let line = line.trim();
    if line.is_empty() {
        return Err("Cancelled".into());
    }
    Ok(line.into())
}
/// 不从管道静默读取参数。空输入、EOF 均不写入。
pub(super) fn interactive(field: &Setting) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() || field.sensitive {
        return Err("Interactive editing needs a terminal and a non-sensitive setting".into());
    }
    eprintln!("{}", help(field));
    let first = ask(field.title)?;
    if let Editor::Choice(values) = field.editor {
        let v = first
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| values.get(n))
            .or_else(|| values.iter().find(|v| v.name == first))
            .ok_or("Invalid option")?;
        let mut args = vec![v.name.into()];
        if v.number {
            args.push(ask(v.label)?);
        }
        return Ok(args);
    }
    Ok(vec![first])
}
pub(super) fn parse(editor: Editor, args: &[String]) -> Result<Value, &'static str> {
    match (editor, args) {
        (Editor::Toggle, [v]) => v
            .parse::<bool>()
            .map(Value::Bool)
            .map_err(|_| "Expected true or false"),
        (Editor::Text | Editor::Duration, [v]) => Ok(Value::String(v.clone())),
        (Editor::Choice(values), [name, tail @ ..]) => {
            let option = values
                .iter()
                .find(|v| v.name == name)
                .ok_or("Unknown option, see --info")?;
            match (option.number, tail) {
                (false, []) => Ok(name.clone().into()),
                (true, [v]) => {
                    Ok(json!({(name):v.parse::<usize>().map_err(|_|"Expected an integer")?}))
                }
                _ => Err("Unexpected option arguments, see --info"),
            }
        }
        _ => Err("Unexpected arguments, see --info"),
    }
}
