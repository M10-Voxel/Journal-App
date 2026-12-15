use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};

use chrono::Local;
use icu_segmenter::SentenceSegmenter;
use rquickjs::{function::Func, CatchResultExt, Context, Function, Promise, Runtime};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{err, ml, pending, stage, Candidate, MailState, Pending, Result};
use crate::{mail_review::{Decision, Queue}, storage::{CalendarImport, Store, Tag}, vault};

const SCRIPT: &str = include_str!("recognizer.js");
const PRELUDE: &str = r#"
globalThis.Intl = {
  DateTimeFormat: () => ({ resolvedOptions: () => ({ timeZone: "" }) }),
  Segmenter: class {
    segment(text) {
      return JSON.parse(sentenceOffsets(text)).slice(1).map((end, i, offsets) => {
        const index = i === 0 ? 0 : offsets[i - 1];
        return { segment: text.slice(index, end), index };
      });
    }
  }
};
globalThis.TextEncoder = class { encode(text) { return text; } };
globalThis.crypto = {
  subtle:{ digest(algorithm, text) {
    if (algorithm !== 'SHA-256') throw new Error('Unsupported digest');
    return Uint8Array.from(sha256(text).match(/../g), hex => parseInt(hex,16));
  } }
};
"#;

#[derive(Deserialize)]
struct Extraction {
    candidates: Vec<Candidate>,
    notice: String,
    #[serde(default)]
    tags: Vec<Tag>,
}

fn reply(result: Result<impl serde::Serialize>) -> String {
    match result {
        Ok(value) => json!({ "value": value }).to_string(),
        Err(error) => json!({ "error": error }).to_string(),
    }
}

fn read_message(
    item: &Pending,
    tags: &[Tag],
    date: &str,
    language: &str,
    analyze: Option<impl Fn(String) -> Result<Value> + 'static>,
) -> Result<Extraction> {
    let runtime = Runtime::new().map_err(err)?;
    runtime.set_memory_limit(96 * 1024 * 1024);
    let deadline = Instant::now() + Duration::from_secs(12);
    let in_model = std::sync::Arc::new(AtomicBool::new(false));
    let interrupted = in_model.clone();
    let expensive = std::sync::Arc::new(std::sync::Mutex::new(deadline));
    let interrupt_at = expensive.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        !interrupted.load(Ordering::Relaxed) && interrupt_at.lock().is_ok_and(|at| Instant::now() >= *at)
    })));
    let context = Context::full(&runtime).map_err(err)?;
    let source = serde_json::to_string(item).map_err(err)?;
    let tags = serde_json::to_string(tags).map_err(err)?;
    let with_model = analyze.is_some();
    context.with(|ctx| -> Result<_> {
        let globals = ctx.globals();
        globals.set("sha256", Func::from(|text: String| format!("{:x}", Sha256::digest(text)))).map_err(err)?;
        globals.set("sentenceOffsets", Func::from(|text: String| {
            let utf16: Vec<_> = text.encode_utf16().collect();
            let offsets: Vec<_> = SentenceSegmenter::new(Default::default()).segment_utf16(&utf16).collect();
            serde_json::to_string(&offsets).expect("integer indices")
        })).map_err(err)?;
        globals.set("importIcs", Func::from(|content: String, year: i32, untitled: String| {
            reply(crate::calendar_ics::calendar_import(content, year, String::new(), Some(json!({ "untitled": untitled }))))
        })).map_err(err)?;
        globals.set("analyzeMail", Func::from(move |text: String| {
            in_model.store(true, Ordering::Relaxed);
            let result = analyze.as_ref().map_or_else(|| Err("Mailmodell nicht eingerichtet".into()), |run| run(text));
            if let Ok(mut at) = expensive.lock() { *at = Instant::now() + Duration::from_secs(12); }
            in_model.store(false, Ordering::Relaxed);
            reply(result)
        })).map_err(err)?;
        ctx.eval::<(), _>(PRELUDE).catch(&ctx).map_err(err)?;
        ctx.eval::<(), _>(SCRIPT).catch(&ctx).map_err(err)?;
        let recognize: Function = globals.get("readMail").catch(&ctx).map_err(err)?;
        let result: Promise = recognize.call((source, tags, date, language, with_model)).catch(&ctx).map_err(err)?;
        let json = result.finish::<String>().catch(&ctx).map_err(|error| {
            format!("Mailauswertung: {}", error.to_string().lines().next().unwrap_or_default())
        })?;
        serde_json::from_str(&json).map_err(err)
    })
}

/// Drain the local spool and apply automatic proposals through the same gate as the desktop.
pub fn process(vault_dir: &Path, mail: &Arc<MailState>, model: &Arc<ml::MlState>, model_dir: &Path) -> Result<()> {
    let mut store = Store::open(&vault_dir.join(vault::DB)).map_err(err)?;
    let language = store.interface_language().map_err(err)?;
    let model_status = ml::status(model, mail, model_dir)?;
    let today = Local::now().date_naive().to_string();
    let mut failed = None;
    loop {
        let batch = pending(mail)?;
        let count = batch.len();
        if count == 0 { break; }
        let mut completed = 0;
        for item in batch {
            let tags = store.tags().map_err(err)?;
            let (model, mail_for_model, model_dir) = (model.clone(), mail.clone(), model_dir.to_path_buf());
            let analyze = (model_status.enabled && model_status.installed).then_some(move |text: String| {
                serde_json::to_value(ml::analyze(&model, &mail_for_model, &model_dir, text)?).map_err(err)
            });
            match read_message(&item, &tags, &today, &language, analyze) {
                Ok(result) => {
                    let added: Vec<_> = result.tags.into_iter().filter(|tag| !tags.iter().any(|known| known.id == tag.id)).collect();
                    store.add_mail_tags(&added).map_err(err)?;
                    stage(mail, item.account.id, item.message.key, result.candidates, result.notice)?;
                    completed += 1;
                }
                Err(error) => { failed.get_or_insert(error); }
            }
        }
        // A missing model must not trigger a retry loop for the same unstructured mails.
        if count < 50 || completed == 0 { break; }
    }
    if let Some(mut queue) = Queue::open(vault_dir)? {
        for candidate in queue.list()?.into_iter().filter(|item| item.automatic) {
            let Some(candidate) = queue.pending(&candidate.id)? else { continue };
            let import = CalendarImport { date: candidate.date, entry: candidate.entry, tag: candidate.tag };
            queue.decide(&mut store, &candidate.id, Some(import), Decision::Automatic)?;
        }
    }
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail_service::Message;

    fn test_message(subject: &str, body: &str, calendars: Vec<String>) -> Pending {
        Pending {
            account: serde_json::from_value(json!({"id":"test","provider":"custom","label":"Test","email":"a@example.invalid","protocol":"imap","enabled":true})).unwrap(),
            message: Message { key: "synthetic".into(), subject: subject.into(), sender: "test@example.invalid".into(), sent_at: 1700000000,
                text: body.into(), html: String::new(), calendars, notice: String::new() },
        }
    }

    #[test]
    fn embedded_engine_rejects_promotions_and_reads_ics_without_a_browser() {
        let input = test_message("Newsletter: Game Release", "Save 20% on 12 December. Unsubscribe.", Vec::new());
        let none = None::<fn(String) -> Result<Value>>;
        assert!(read_message(&input, &[], "2026-12-10", "en", none).unwrap().candidates.is_empty());

        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:fixture\r\nDTSTAMP:20261010T100000Z\r\nDTSTART:20261212T143000\r\nSUMMARY:Meeting\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let input = test_message("Invitation", "See attached", vec![ics.into()]);
        let result = read_message(&input, &[], "2026-12-10", "en", none).unwrap();
        assert_eq!(result.candidates[0].date, "2026-12-12");
        assert_eq!(result.candidates[0].entry.time.as_deref(), Some("14:30"));
        assert!(result.candidates[0].automatic);
    }
    #[test]
    fn embedded_engine_uses_the_same_model_output_and_keeps_free_text_manual() {
        let fixtures: Vec<Value> = serde_json::from_str(include_str!("../../../../tests/fixtures/mail-ml-model-output.json")).unwrap();
        let sample = fixtures.into_iter().find(|value| value["id"] == "simple-relative").unwrap();
        let mut input = test_message("", sample["text"].as_str().unwrap(), Vec::new());
        input.message.sent_at = chrono::DateTime::parse_from_rfc3339("2026-10-31T12:00:00+01:00").unwrap().timestamp();
        let result = read_message(&input, &[], "2026-10-31", "de", Some(move |text: String| {
            assert_eq!(text, sample["text"].as_str().unwrap());
            Ok(sample.clone())
        })).unwrap();
        let result = &result.candidates[0];
        assert_eq!(result.entry.text, "Treffen");
        assert_eq!(result.date, "2026-11-01");
        assert_eq!(result.entry.time.as_deref(), Some("17:00"));
        assert!(!result.automatic);
    }

}
