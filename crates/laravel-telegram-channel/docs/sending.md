# Writing Messages

- [Introduction](#introduction)
- [Writing a Telegram method](#writing-a-telegram-method)
- [Message options](#message-options)
- [Formatting](#formatting)
    - [HTML](#html)
    - [MarkdownV2](#markdownv2)
- [Inline keyboards](#inline-keyboards)
- [Limits checked before sending](#limits-checked-before-sending)
- [Sending and queueing](#sending-and-queueing)
- [Choosing channels per notifiable](#choosing-channels-per-notifiable)
- [What the channel sends](#what-the-channel-sends)

<a name="introduction"></a>
## Introduction

A notification builds one `TelegramMessage` for each notifiable that receives it. A message is text, with an optional parse mode that formats it, optional rows of inline keyboard buttons, and a few delivery options. The channel sends it with the Bot API's `sendMessage` method to the notifiable's [route](routing.md).

The channel sends text messages only. Photos, documents, polls, and other message types aren't supported.

<a name="writing-a-telegram-method"></a>
## Writing a Telegram method

Add a method marked `#[via(Telegram)]` to the notification's `#[notification]` impl. It takes the notifiable and returns the message:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Button, Route, Telegram, TelegramMessage};

pub struct User {
    pub telegram_chat_id: Option<i64>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

pub struct DeployFinished {
    pub deploy_id: i64,
}

#[notification]
impl DeployFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(format!("<b>Deploy #{}</b> finished.", self.deploy_id))
            .html()
            .buttons([Button::url("Open", format!("https://example.com/deploys/{}", self.deploy_id))])
    }
}
```

The method may return anything that converts into a `TelegramMessage`. A `String` or `&str` becomes a plain-text message:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram};

pub struct User {
    pub telegram_chat_id: Option<i64>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

pub struct BackupFinished;

#[notification]
impl BackupFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> &'static str {
        "The nightly backup finished."
    }
}
```

To build a message that can fail, such as one with a URL from `route!`, return `laravel::Result<TelegramMessage>`; an error aborts the send before any message goes out.

<a name="message-options"></a>
## Message options

`TelegramMessage::new(text)` starts a plain-text message, and each method below returns the message with one more option set:

| Method | Field | Sends | Effect |
| --- | --- | --- | --- |
| `new(text)` | `text` | `text` | The message's text, at most 4,096 characters |
| `html()` | `parse_mode: Some(ParseMode::Html)` | `parse_mode: "HTML"` | Formats the text as [HTML](#html) |
| `markdown_v2()` | `parse_mode: Some(ParseMode::MarkdownV2)` | `parse_mode: "MarkdownV2"` | Formats the text as [MarkdownV2](#markdownv2) |
| `buttons(row)` | `keyboard` | `reply_markup.inline_keyboard` | Adds a row of [inline keyboard buttons](#inline-keyboards) |
| `silent()` | `silent: true` | `disable_notification: true` | Delivers the message without a notification sound |
| `protected()` | `protected: true` | `protect_content: true` | Keeps the message from being forwarded or saved |
| `without_link_preview()` | `link_preview: false` | `link_preview_options.is_disabled: true` | Hides the preview of the first link in the text |

The fields are public, so tests can read them. `link_preview` is `true` unless you call `without_link_preview`. The struct is `#[non_exhaustive]`, so build it with the methods above rather than a struct literal. Calling `html` and then `markdown_v2` keeps the last parse mode.

<a name="formatting"></a>
## Formatting

Without a parse mode, Telegram shows the text exactly as written. With one, Telegram reads markup in the text, and it refuses a message whose markup it can't parse: the send fails with `TelegramError::Request`, and Telegram's description says `can't parse entities`. The channel doesn't escape anything for you, so escape every value you insert into formatted text.

<a name="html"></a>
### HTML

`html()` formats the text with Telegram's HTML subset: `<b>`, `<i>`, `<u>`, `<s>`, `<a href="...">`, `<code>`, `<pre>`, `<blockquote>`, and a few more. Escape `&`, `<`, and `>` in inserted values as `&amp;`, `&lt;`, and `&gt;`:

```rust
use laravel_telegram_channel::TelegramMessage;

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

let customer = "Smith & <Sons>";
let message = TelegramMessage::new(format!("<b>New order</b> from {}", escape_html(customer))).html();

assert_eq!(message.text, "<b>New order</b> from Smith &amp; &lt;Sons&gt;");
```

HTML is the easier parse mode to generate safely, because only three characters need escaping.

<a name="markdownv2"></a>
### MarkdownV2

`markdown_v2()` formats the text with Telegram's `MarkdownV2`: `*bold*`, `_italic_`, `__underline__`, `~strikethrough~`, `` `code` ``, and `[text](url)`. Every one of the characters ``_ * [ ] ( ) ~ ` > # + - = | { } . !`` that isn't markup, and the backslash itself, needs a backslash in front of it, including a `.` or `-` in a plain sentence:

```rust
use laravel_telegram_channel::TelegramMessage;

fn escape_markdown_v2(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if "_*[]()~`>#+-=|{}.!\\".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

let message = TelegramMessage::new(format!("*Deploy finished* on {}", escape_markdown_v2("forge-1.example.com"))).markdown_v2();

assert_eq!(message.text, r"*Deploy finished* on forge\-1\.example\.com");
```

<a name="inline-keyboards"></a>
## Inline keyboards

Each call to `buttons` adds one row of buttons under the message, and the rows appear in the order you add them. A button either opens a URL or sends data back to your bot:

- `Button::url(label, url)` opens the URL. Telegram accepts `http`, `https`, and `tg://` URLs.
- `Button::callback(label, data)` sends `data`, 1 to 64 bytes, to your bot as a callback query. Receiving callback queries is up to your bot's own update handling; this crate doesn't receive updates.

```rust
use laravel_telegram_channel::{Button, ButtonAction, TelegramMessage};

let message = TelegramMessage::new("Deploy #42 failed.")
    .buttons([
        Button::url("Logs", "https://example.com/deploys/42/logs"),
        Button::url("Diff", "https://example.com/deploys/42/diff"),
    ])
    .buttons([Button::callback("Retry", "deploy:42:retry")]);

assert_eq!(message.keyboard.len(), 2);
assert_eq!(message.keyboard[1][0].action, ButtonAction::Callback("deploy:42:retry".to_owned()));
```

`Button` has public `text` and `action` fields, and `ButtonAction` is `Url(String)` or `Callback(String)`. A row with no buttons is left out of the request.

<a name="limits-checked-before-sending"></a>
## Limits checked before sending

The channel checks each message as the notification builds it, before anything is sent. This happens when you `send`, when you `queue`, and under `notification::fake()`, so a message Telegram would refuse fails in the code that sends it, and in your tests. The check rejects:

- text that is empty or only whitespace;
- text longer than 4,096 characters;
- a button whose label is empty or only whitespace;
- a URL button whose URL doesn't parse as a URL;
- a callback button whose data is empty or longer than 64 bytes.

A message that breaks any of these fails with `TelegramError::InvalidMessage`, whose `problems` lists every problem found, such as `button 1 in row 2: the callback data has 70 bytes; Telegram allows 1 to 64`. [Failures and Errors](errors.md) shows how to find it.

The check counts the characters of `text` as you wrote it, markup included, so a formatted message whose visible text fits might still fail it. It doesn't check that the markup parses; Telegram does that when it receives the message.

<a name="sending-and-queueing"></a>
## Sending and queueing

Send or queue the notification as the framework's `notifications.md` guide describes. `send` waits for Telegram to accept the message. `queue` sends it from a queue worker, so an HTTP response doesn't wait on Telegram:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_telegram_channel::{Route, Telegram, TelegramMessage};

pub struct User {
    pub telegram_chat_id: Option<i64>,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

pub struct DeployFinished {
    pub deploy_id: i64,
}

#[notification]
impl DeployFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(format!("Deploy #{} finished.", self.deploy_id))
    }
}

pub async fn notify_now(user: &User) -> laravel::Result<()> {
    notification::to(user).send(DeployFinished { deploy_id: 42 }).await?;

    Ok(())
}

pub async fn notify_later(user: &User) -> laravel::Result<()> {
    notification::to(user).queue(DeployFinished { deploy_id: 42 }).await?;

    Ok(())
}
```

A queued Telegram message is its own job, on the default queue connection and queue unless you call `on_connection` or `on_queue`. [Failures and Errors](errors.md#queued-deliveries) describes how the job retries.

<a name="choosing-channels-per-notifiable"></a>
## Choosing channels per notifiable

By default, a notification goes out on every channel it has a method for, and the channel skips a notifiable whose route is `None`. To decide per notifiable, add a `channels` method and add `Telegram` to the selection:

```rust
use laravel::notification;
use laravel::notification::{Receives, Selected};
use laravel_telegram_channel::{Route, Telegram, TelegramMessage};

pub struct User {
    pub telegram_chat_id: Option<i64>,
    pub telegram_alerts: bool,
}

impl Receives<Telegram> for User {
    fn route(&self) -> Option<Route> {
        self.telegram_chat_id.map(Route::chat)
    }
}

pub struct DeployFinished {
    pub deploy_id: i64,
}

#[notification]
impl DeployFinished {
    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> TelegramMessage {
        TelegramMessage::new(format!("Deploy #{} finished.", self.deploy_id))
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.telegram_alerts {
            channels.add(Telegram);
        }
    }
}
```

`channels.add(Telegram)` compiles only when the notification has a `#[via(Telegram)]` method and the notifiable implements `Receives<Telegram>`.

<a name="what-the-channel-sends"></a>
## What the channel sends

For each message, the channel posts one JSON request to `<TELEGRAM_API_URL>/bot<token>/SendMessage`, with the route's token or `TELEGRAM_BOT_TOKEN`. The body has `chat_id` and `text`, and only the options you set: `parse_mode`, `reply_markup`, `disable_notification`, `protect_content`, and `link_preview_options`. For example, the message in [Writing a Telegram method](#writing-a-telegram-method) to chat `42` sends:

```json
{
    "chat_id": 42,
    "text": "<b>Deploy #42</b> finished.",
    "parse_mode": "HTML",
    "reply_markup": {
        "inline_keyboard": [[{ "text": "Open", "url": "https://example.com/deploys/42" }]]
    }
}
```

Telegram's `ok` reply means it accepted the message.
