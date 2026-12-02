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
#[non_exhaustive]
pub struct DiscordMessage {
    /// The text, at most 2,000 characters.
    pub content: Option<String>,
    /// Up to ten embeds.
    pub embeds: Vec<Embed>,
    /// The name a webhook posts under. A bot always posts under its own name.
    pub username: Option<String>,
    /// The avatar a webhook posts with. A bot always posts with its own avatar.
    pub avatar_url: Option<String>,
    /// Read the message aloud with text-to-speech.
    pub tts: bool,
}

/// A rich embed: a card with a title, description, fields, and images.
///
/// ```
/// use laravel_discord_channel::Embed;
///
/// let embed = Embed::new()
///     .title("Invoice paid")
///     .description("Invoice #42 is paid.")
///     .color(0x2ECC71)
///     .inline_field("Amount", "$1,200.00")
///     .thumbnail("https://example.com/logo.png");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Embed {
    /// The title, at most 256 characters.
    pub title: Option<String>,
    /// The text under the title, at most 4,096 characters.
    pub description: Option<String>,
    /// The URL the title links to.
    pub url: Option<String>,
    /// The color of the left border, as in `0x5865F2`.
    pub color: Option<u32>,
    /// The author's name above the title, at most 256 characters.
    pub author: Option<String>,
    /// Up to 25 fields.
    pub fields: Vec<EmbedField>,
    /// The URL of a large image.
    pub image_url: Option<String>,
    /// The URL of a small image in the corner.
    pub thumbnail_url: Option<String>,
    /// The footer's text, at most 2,048 characters.
    pub footer: Option<String>,
}

/// A name and value in an [`Embed`].
///
/// ```
/// use laravel_discord_channel::{Embed, EmbedField};
///
/// let embed = Embed::new().inline_field("Branch", "main");
///
/// assert_eq!(embed.fields[0].name, "Branch");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmbedField {
    /// The field's name, at most 256 characters.
    pub name: String,
    /// The field's value, at most 1,024 characters.
    pub value: String,
    /// Whether the field shares its line with the inline fields next to it.
    pub inline: bool,
}

impl DiscordMessage {
    /// A message with this text.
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

    /// Add an embed.
    #[must_use]
    pub fn embed(mut self, embed: Embed) -> Self {
        self.embeds.push(embed);
        self
    }

    /// The name a webhook posts under.
    #[must_use]
    pub fn username(mut self, username: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self
    }

    /// The avatar a webhook posts with.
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
    /// A message with this text.
    fn from(content: String) -> Self {
        Self::new(content)
    }
}

impl From<&str> for DiscordMessage {
    /// A message with this text.
    fn from(content: &str) -> Self {
        Self::new(content)
    }
}

impl Embed {
    /// An empty embed.
    pub fn new() -> Self {
        Self::default()
    }

    /// The title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The text under the title.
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

    /// The author's name above the title.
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

    /// The URL of a large image.
    #[must_use]
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image_url = Some(url.into());
        self
    }

    /// The URL of a small image in the corner.
    #[must_use]
    pub fn thumbnail(mut self, url: impl Into<String>) -> Self {
        self.thumbnail_url = Some(url.into());
        self
    }

    /// The footer's text.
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
