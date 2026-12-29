//! 命令行仅解析输入形状，所有入口最终经过同一个候选快照校验。
use crate::settings::{Editor, Setting};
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
                    v.number
                        .map(|spec| format!(
                            " <n> ({}..={}, default {})",
                            spec.min, spec.max, spec.default
                        ))
                        .unwrap_or_default(),
                    v.label
                ));
            }
        }
        Editor::Toggle => output.push_str("\ntrue / false"),
        Editor::Duration => output.push_str("\n1ms .. 60s"),
        Editor::Text => {}
        Editor::List => output.push_str("\n空格分隔，使用 [] 清空"),
    }
    output
}
/// 空输入与 EOF 取消编辑，不写入空值。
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
        if v.number.is_some() {
            args.push(ask(v.label)?);
        }
        return Ok(args);
    }
    Ok(vec![first])
}
/// 解析参数形状，完整范围校验留给配置事务。
pub(super) fn parse(editor: Editor, args: &[String]) -> Result<Value, &'static str> {
    match (editor, args) {
        (Editor::List, [v]) if v == "[]" => Ok(json!([])),
        (Editor::List, _) => Ok(json!(
            args.iter()
                .flat_map(|s| s.split_whitespace())
                .collect::<Vec<_>>()
        )),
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
                (None, []) => Ok(name.clone().into()),
                (Some(spec), []) => Ok(json!({(name):spec.default})),
                (Some(_), [v]) => {
                    Ok(json!({(name):v.parse::<usize>().map_err(|_|"Expected an integer")?}))
                }
                _ => Err("Unexpected option arguments, see --info"),
            }
        }
        _ => Err("Unexpected arguments, see --info"),
    }
}
