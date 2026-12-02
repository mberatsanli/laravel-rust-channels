//! Discord's documented message and embed limits, checked before a message is sent so a message
//! Discord would refuse fails in the code that sends it, and in tests.

use crate::message::{DiscordMessage, Embed};

const CONTENT_LIMIT: usize = 2000;
const EMBEDS_LIMIT: usize = 10;
const EMBED_TOTAL_LIMIT: usize = 6000;
const FIELDS_LIMIT: usize = 25;

impl DiscordMessage {
    pub(crate) fn check(&self) -> laravel::Result<()> {
        let mut check = Check::default();
        let content = self.content.as_deref().unwrap_or_default();
        if content.trim().is_empty() && self.embeds.is_empty() {
            check.fail("the message", "has no content and no embeds".to_owned());
        }
        check.length("the message", "content", content, CONTENT_LIMIT);
        if let Some(username) = &self.username {
            let length = username.chars().count();
            if !(1..=80).contains(&length) {
                check.fail(
                    "the message",
                    format!("username has {length} characters; Discord allows 1 to 80"),
                );
            }
        }
        if self.embeds.len() > EMBEDS_LIMIT {
            check.fail(
                "the message",
                format!("has {} embeds; Discord allows {EMBEDS_LIMIT}", self.embeds.len()),
            );
        }
        let total: usize = self.embeds.iter().map(Embed::characters).sum();
        if total > EMBED_TOTAL_LIMIT {
            check.fail(
                "the message",
                format!("embeds have {total} characters in all; Discord allows {EMBED_TOTAL_LIMIT}"),
            );
        }
        for (index, embed) in self.embeds.iter().enumerate() {
            check.embed(&format!("embed {}", index + 1), embed);
        }

        match check.problems.as_slice() {
            [] => Ok(()),
            problems => Err(laravel::Error::msg(format!(
                "the Discord message can't be sent: {}",
                problems.join("; ")
            ))),
        }
    }
}

impl Embed {
    /// The characters that count toward Discord's limit across a message's embeds.
    fn characters(&self) -> usize {
        let texts = [&self.title, &self.description, &self.author, &self.footer];
        let texts: usize = texts.into_iter().flatten().map(|text| text.chars().count()).sum();
        let fields: usize = self
            .fields
            .iter()
            .map(|field| field.name.chars().count() + field.value.chars().count())
            .sum();

        texts + fields
    }
}

#[derive(Default)]
struct Check {
    problems: Vec<String>,
}

impl Check {
    fn embed(&mut self, place: &str, embed: &Embed) {
        let optional = |text: &Option<String>| text.as_deref().unwrap_or_default().to_owned();
        self.length(place, "title", &optional(&embed.title), 256);
        self.length(place, "description", &optional(&embed.description), 4096);
        self.length(place, "author", &optional(&embed.author), 256);
        self.length(place, "footer", &optional(&embed.footer), 2048);
        if embed.fields.len() > FIELDS_LIMIT {
            self.fail(
                place,
                format!("has {} fields; Discord allows {FIELDS_LIMIT}", embed.fields.len()),
            );
        }
        for (index, field) in embed.fields.iter().enumerate() {
            let place = format!("{place} field {}", index + 1);
            if field.name.trim().is_empty() || field.value.trim().is_empty() {
                self.fail(&place, "needs a name and a value".to_owned());
            }
            self.length(&place, "name", &field.name, 256);
            self.length(&place, "value", &field.value, 1024);
        }
    }

    fn length(&mut self, place: &str, what: &str, text: &str, most: usize) {
        let length = text.chars().count();
        if length > most {
            self.fail(place, format!("{what} has {length} characters; Discord allows {most}"));
        }
    }

    fn fail(&mut self, place: &str, problem: String) {
        self.problems.push(format!("{place}: {problem}"));
    }
}
