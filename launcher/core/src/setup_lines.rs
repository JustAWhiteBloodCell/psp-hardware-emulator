//! Reads the lines of tools/start.py. See docs/launcher.md#setup

use crate::setup::{Event, Failure, Question, Step, Updater};
use serde_json::Value;

/// Gives `None` for a line that is not a complete event.
pub fn read(line: &str) -> Option<Event> {
    let line: Value = serde_json::from_str(line).ok()?;
    let step = || text(&line, "step");
    Some(match line.get("event")?.as_str()? {
        "steps" => Event::Steps(list(&line, "steps", read_step)?),
        "start" => Event::Start(step()?),
        "done" => Event::Done(step()?),
        "progress" => Event::Progress(step()?, number(&line, "done")?, number(&line, "of")?),
        "ask" if line.get("id")? == "network" => Event::Ask(Question {
            text: text(&line, "text")?,
            address: text(&line, "address")?,
        }),
        "error" => Event::Error(Failure {
            step: step(),
            code: text(&line, "code")?,
            text: text(&line, "text")?,
            commands: list(&line, "commands", read_text)?,
            absent: if line.get("code")? == "ark-files" {
                list(&line, "absent", read_text)?
            } else {
                Vec::new()
            },
        }),
        "ready" => Event::Ready(text(&line, "console")?.into()),
        "check" => Event::Check(read_check(&line)?),
        _ => return None,
    })
}

fn read_step(step: &Value) -> Option<Step> {
    Some(Step {
        id: text(step, "id")?,
        text: text(step, "text")?,
    })
}

fn read_check(line: &Value) -> Option<Updater> {
    let refusal = if line.get("can_start")?.as_bool()? {
        None
    } else {
        Some(text(line, "reason")?)
    };
    Some(Updater {
        firmware: text(line, "version")?.parse().ok()?,
        needs_ark: line.get("needs_ark")?.as_bool()?,
        absent: list(line, "absent", read_text)?,
        refusal,
    })
}

fn read_text(value: &Value) -> Option<String> {
    Some(value.as_str()?.to_owned())
}

fn text(value: &Value, name: &str) -> Option<String> {
    Some(value.get(name)?.as_str()?.to_owned())
}

fn number(value: &Value, name: &str) -> Option<u64> {
    value.get(name)?.as_u64()
}

fn list<T>(value: &Value, name: &str, read: fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.get(name)?.as_array()?.iter().map(read).collect()
}
