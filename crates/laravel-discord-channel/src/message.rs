use serde::{Deserialize, Serialize};

/// A Discord message: text content and up to ten embeds.
///
/// ```
/// use laravel_discord_channel::{DiscordMessage, Embed};
///
/// let message = DiscordMessage::new("Deploy finished")
///     .embed(
///         Embed::new()
///             .title("forge-1")
///             .url("https://example.com/deploys/42")
///             .color(0x5865F2)
///             .inline_field("Branch", "main")
///             .inline_field("Duration", "42s")
///             .footer("Deployed by Taylor"),
///     )
///     .username("Deploy Bot");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscordMessage {
    pub content: Option<String>,
    pub embeds: Vec<Embed>,
    /// The name a webhook posts under. A bot always posts under its own name.
    pub username: Option<String>,
    /// The avatar a webhook posts with. A bot always posts with its own avatar.
    pub avatar_url: Option<String>,
    pub tts: bool,
}

/// A rich embed: a card with a title, description, fields, and images.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Embed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<u32>,
    pub author: Option<String>,
    pub fields: Vec<EmbedField>,
    pub image_url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub footer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
    pub inline: bool,
}

impl DiscordMessage {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            ..Self::default()
        }
    }

    /// A message of embeds alone, with no text content.
    pub fn embeds(embeds: impl IntoIterator<Item = Embed>) -> Self {
        Self {
            embeds: embeds.into_iter().collect(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn embed(mut self, embed: Embed) -> Self {
        self.embeds.push(embed);
        self
    }

    #[must_use]
    pub fn username(mut self, username: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self
    }

    #[must_use]
    pub fn avatar_url(mut self, url: impl Into<String>) -> Self {
        self.avatar_url = Some(url.into());
        self
    }

    /// Read the message aloud with text-to-speech.
    #[must_use]
    pub fn tts(mut self) -> Self {
        self.tts = true;
        self
    }
}

impl From<String> for DiscordMessage {
    fn from(content: String) -> Self {
        Self::new(content)
    }
}

impl From<&str> for DiscordMessage {
    fn from(content: &str) -> Self {
        Self::new(content)
    }
}

impl Embed {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The URL the title links to.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// The color of the embed's left border, as in `0x5865F2`.
    #[must_use]
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    #[must_use]
    pub fn author(mut self, name: impl Into<String>) -> Self {
        self.author = Some(name.into());
        self
    }

    /// A field on a line of its own.
    #[must_use]
    pub fn field(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.push_field(name.into(), value.into(), false)
    }

    /// A field that shares its line with the inline fields next to it.
    #[must_use]
    pub fn inline_field(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.push_field(name.into(), value.into(), true)
    }

    #[must_use]
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image_url = Some(url.into());
        self
    }

    #[must_use]
    pub fn thumbnail(mut self, url: impl Into<String>) -> Self {
        self.thumbnail_url = Some(url.into());
        self
    }

    #[must_use]
    pub fn footer(mut self, text: impl Into<String>) -> Self {
        self.footer = Some(text.into());
        self
    }

    fn push_field(mut self, name: String, value: String, inline: bool) -> Self {
        self.fields.push(EmbedField { name, value, inline });
        self
    }
}
