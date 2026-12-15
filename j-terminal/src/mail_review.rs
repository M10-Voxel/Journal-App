use chrono::NaiveDate;
use journal_core::{
    mail_review::{Candidate, Decision, Queue},
    storage::CalendarImport,
};

use crate::texts::{mail as copy, settings::tr};
use crate::{mail_preview, strings, App, MailReviewFields, MailReviewLabels};

pub(super) struct Draft {
    item: Candidate,
    tag_ids: Vec<String>,
    fields: MailReviewFields,
}

impl Draft {
    fn edited(&self, fields: &MailReviewFields) -> Option<CalendarImport> {
        let tag = usize::try_from(fields.tag - 1)
            .ok()
            .and_then(|i| self.tag_ids.get(i))
            .cloned();
        edited_import(&self.item, fields, tag)
    }
}

impl App {
    pub(super) fn open_mail_review(&mut self, id: String) {
        if let Err(error) = self.try_open_mail_review(id) {
            self.state.mail_status(error, true);
            self.draw();
        }
    }

    fn try_open_mail_review(&mut self, id: String) -> Result<(), String> {
        let language = self.state.language;
        let stale = || tr(copy::STALE, language).to_owned();
        let journal = self.state.journal.as_ref().ok_or_else(stale)?;
        let queue = Queue::open(&journal.vault)?.ok_or_else(stale)?;
        let item = queue.pending(&id)?.ok_or_else(stale)?;
        let tags = journal.store.tags().map_err(|error| error.to_string())?;
        let tag_index = tags
            .iter()
            .position(|tag| Some(&tag.id) == item.entry.tag.as_ref())
            .map_or(0, |i| i as i32 + 1);
        let tag_ids = tags.iter().map(|tag| tag.id.clone()).collect();
        let t = |message| tr(message, language).into();
        self.bar.set_mail_review_labels(MailReviewLabels {
            heading: t(copy::INBOX),
            title: t(copy::TITLE),
            date: t(copy::DATE),
            start: t(copy::START),
            end: t(copy::END),
            tag: t(copy::TAG),
            visible: t(copy::VISIBLE),
            important: t(copy::IMPORTANT),
            accept: t(copy::ACCEPT),
            reject: t(copy::REJECT),
            close: t(copy::CLOSE),
            previous: t(copy::PREVIOUS),
            next: t(copy::NEXT),
            ctrl: t(copy::CTRL),
        });
        self.bar.set_mail_review_tags(strings(
            std::iter::once(tr(copy::NO_TAG, language).to_owned())
                .chain(tags.into_iter().map(|tag| tag.name)),
        ));
        self.bar
            .set_mail_review_subject(item.subject.clone().into());
        self.bar.set_mail_review_sender(item.sender.clone().into());
        self.bar
            .set_mail_review_evidence(item.evidence.clone().into());
        self.bar
            .set_mail_review_message(mail_preview::body(&item.entry.description));
        self.bar.set_mail_review_error(Default::default());
        let fields = MailReviewFields {
            title: item.entry.text.clone().into(),
            date: item.date.clone().into(),
            start: item.entry.time.clone().unwrap_or_default().into(),
            end: item.entry.end.clone().unwrap_or_default().into(),
            tag: tag_index,
            visible: item.entry.show_in_journal,
            important: item.entry.priority,
        };
        self.mail_review = Some(Draft {
            item,
            tag_ids,
            fields: fields.clone(),
        });
        self.bar.set_mail_review_fields(fields.clone());
        self.bar.set_mail_review_open(true);
        self.preview_mail(fields);
        Ok(())
    }

    pub(super) fn preview_mail(&mut self, fields: MailReviewFields) {
        let Some(draft) = &mut self.mail_review else {
            return;
        };
        self.state.mail_draft = draft
            .edited(&fields)
            .and_then(|edited| Some((edited.date.parse().ok()?, edited.entry)));
        draft.fields = fields;
        self.bar.set_mail_review_error(Default::default());
        let layout = self.state.calendar_view();
        self.draw_calendar(layout);
    }

    pub(super) fn move_mail_date(&mut self, days: i32) {
        let Some(draft) = &self.mail_review else {
            return;
        };
        let day = draft
            .fields
            .date
            .parse::<NaiveDate>()
            .or_else(|_| draft.item.date.parse());
        let Some(day) = day
            .ok()
            .and_then(|day| day.checked_add_signed(chrono::Duration::days(i64::from(days))))
        else {
            return;
        };
        self.set_mail_date(day);
    }

    pub(super) fn set_mail_date(&mut self, day: NaiveDate) {
        let Some(draft) = &self.mail_review else {
            return;
        };
        let mut fields = draft.fields.clone();
        fields.date = day.to_string().into();
        self.bar.set_mail_review_fields(fields.clone());
        self.preview_mail(fields);
    }

    pub(super) fn decide_mail(&mut self, accepted: bool, fields: MailReviewFields) {
        let Some(draft) = &self.mail_review else {
            return;
        };
        let language = self.state.language;
        let stale = || tr(copy::STALE, language).to_owned();
        let result = (|| {
            let edited = if accepted {
                Some(
                    draft
                        .edited(&fields)
                        .ok_or_else(|| tr(copy::INVALID, language).to_owned())?,
                )
            } else {
                None
            };
            let journal = self.state.journal.as_mut().ok_or_else(stale)?;
            let mut queue = Queue::open(&journal.vault)?.ok_or_else(stale)?;
            queue.decide(
                &mut journal.store,
                &draft.item.id,
                edited,
                Decision::ManualWithTag,
            )
        })();
        match result {
            Ok(touched) => {
                let changed = touched.is_some();
                if accepted && changed {
                    self.state.reload();
                }
                let message = if !changed {
                    copy::STALE
                } else if accepted {
                    copy::ACCEPTED
                } else {
                    copy::REJECTED
                };
                self.state
                    .mail_status(tr(message, language).to_owned(), !changed);
                self.close_mail_review();
            }
            Err(error) => self.bar.set_mail_review_error(error.into()),
        }
    }

    pub(super) fn close_mail_review(&mut self) {
        self.mail_review = None;
        self.state.mail_draft = None;
        self.bar.set_mail_review_open(false);
        self.bar.set_mail_review_message(Default::default());
        self.draw();
        self.bar.invoke_focus_search();
    }
}

fn edited_import(
    item: &Candidate,
    fields: &MailReviewFields,
    tag: Option<String>,
) -> Option<CalendarImport> {
    let title = fields.title.trim();
    let date = chrono::NaiveDate::parse_from_str(fields.date.trim(), "%Y-%m-%d").ok()?;
    if title.is_empty() || title.len() > 8000 {
        return None;
    }
    let time = mail_time(&fields.start, false)?;
    let end = mail_time(&fields.end, true)?;
    if let Some((_, end)) = &end {
        if time
            .as_ref()
            .is_none_or(|(_, start)| end <= start || end - start > 366 * 1440)
        {
            return None;
        }
    }
    let mut entry = item.entry.clone();
    entry.text = title.to_owned();
    entry.time = time.map(|(text, _)| text);
    entry.end = end.map(|(text, _)| text);
    entry.tag = tag;
    entry.show_in_journal = fields.visible;
    entry.priority = fields.important;
    Some(CalendarImport {
        date: date.to_string(),
        entry,
        tag: None,
    })
}

// A multiday mail appointment stores its end as hours since the first day.
fn mail_time(input: &str, end: bool) -> Option<Option<(String, u32)>> {
    let input = input.trim();
    if input.is_empty() {
        return Some(None);
    }
    let (hour, minute) = input.split_once(':')?;
    if hour.is_empty()
        || minute.len() != 2
        || !input
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b':')
    {
        return None;
    }
    let hour = hour.parse::<u32>().ok()?;
    let minute = minute.parse::<u32>().ok()?;
    if minute > 59 || hour > if end { 8784 } else { 23 } {
        return None;
    }
    Some(Some((format!("{hour:02}:{minute:02}"), hour * 60 + minute)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_edits_validate_point_times_and_extended_end_times() {
        assert_eq!(
            mail_time(" 9:05 ", false),
            Some(Some(("09:05".into(), 545)))
        );
        assert_eq!(mail_time("51:15", true), Some(Some(("51:15".into(), 3075))));
        assert_eq!(mail_time("", true), Some(None));
        for input in ["24:00", "12:60", "12", "09:00:00", "abc", "+2:00"] {
            assert!(mail_time(input, false).is_none());
        }
    }
}
