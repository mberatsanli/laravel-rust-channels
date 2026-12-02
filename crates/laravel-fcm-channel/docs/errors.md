# Failures and Errors

- [Introduction](#introduction)
- [Finding an FCM error](#finding-an-fcm-error)
- [Errors](#errors)
- [Refusals from FCM](#refusals-from-fcm)
    - [Stale tokens](#stale-tokens)
- [Queued deliveries](#queued-deliveries)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

Failures before FCM answers, such as unreadable credentials or a message over 4,096 bytes, are `FcmError`s. When FCM itself refuses a message, such as for a stale registration token, the error is the framework's HTTP client error instead, carrying FCM's response, so you can read its status, and a queued delivery stops retrying a refusal that can't succeed.

<a name="finding-an-fcm-error"></a>
## Finding an FCM error

`notification::to(..).send(..)` returns a `laravel::Error`, which holds the cause in its chain. Find an `FcmError` with `chain` and `downcast_ref`:

```rust
use laravel_fcm_channel::FcmError;

fn fcm_error(error: &laravel::Error) -> Option<&FcmError> {
    error.chain().find_map(|source| source.downcast_ref())
}

fn is_misconfigured(error: &laravel::Error) -> bool {
    matches!(
        fcm_error(error),
        Some(FcmError::Credentials(_) | FcmError::MissingProject(_))
    )
}
```

`FcmError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="errors"></a>
## Errors

| Variant | When | Sending again | What to do |
| --- | --- | --- | --- |
| `Credentials(source)` | The key file in `FCM_CREDENTIALS` couldn't be read or parsed, or no application default credentials were found | Fails until you fix the credentials | Fix the path or the file, as [Credentials](installation.md#credentials) describes. The source says what failed |
| `MissingProject(source)` | `FCM_PROJECT_ID` isn't set, and the credentials don't name a project | Fails until you set the project | Set `FCM_PROJECT_ID` |
| `Token(source)` | Google refused to issue an access token for the service account, such as for a deleted or disabled key | Fails until you replace the key | Create a new key in the Firebase console |
| `TokenTimedOut` | Google's token endpoint didn't answer within 30 seconds | May succeed | Retry later. A [queued delivery](#queued-deliveries) retries on its own |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fails the same way | Fix the message. `problems` lists each problem |

`Credentials` and `MissingProject` happen when the channel first loads the service account, on the first send. Once it has loaded, it keeps the account for the life of the process.

<a name="refusals-from-fcm"></a>
## Refusals from FCM

When FCM answers with a status outside `2xx`, the send fails with `laravel::http::client::Error::Status`, under the message `FCM didn't accept the message`. Its `response()` is FCM's response, whose JSON body has an `error` with a `status` such as `NOT_FOUND`, and often an FCM error code in its `details`:

| Status | FCM's error | Means |
| --- | --- | --- |
| `400` | `INVALID_ARGUMENT` | The message or the token is malformed, such as a token that was never valid, or a field FCM rejects |
| `401` | `THIRD_PARTY_AUTH_ERROR` | Apple or the web push service refused your app's credentials that you uploaded to Firebase |
| `403` | `SENDER_ID_MISMATCH` | The token belongs to another Firebase project |
| `404` | `UNREGISTERED` | The token is no longer valid. [Delete it](#stale-tokens) |
| `429` | `QUOTA_EXCEEDED` | You're sending too fast to the project, a device, or a topic |
| `500`, `503` | `INTERNAL`, `UNAVAILABLE` | FCM had a problem. Retry later |

Read the status from the error:

```rust
use laravel::http::client;

fn fcm_status(error: &laravel::Error) -> Option<u16> {
    error
        .chain()
        .find_map(|source| source.downcast_ref::<client::Error>())
        .and_then(client::Error::response)
        .map(|response| response.status().as_u16())
}
```

<a name="stale-tokens"></a>
### Stale tokens

A registration token stops working when the user uninstalls the app, or the app hasn't connected for a long time. FCM then answers `404` with `UNREGISTERED`, and every later message to the token fails the same way, so delete the token. Send with `send` rather than `queue` so your code sees the error, and run that code from a queued job of your own (see the framework's `queues.md` guide) when the request shouldn't wait for FCM:

```rust
use laravel::http::client;
use laravel::notification;
use laravel::notification::Receives;
use laravel_fcm_channel::{Fcm, FcmMessage, Route};

pub struct Device {
    pub id: i64,
    pub fcm_token: Option<String>,
}

impl Receives<Fcm> for Device {
    fn route(&self) -> Option<Route> {
        self.fcm_token.clone().map(Route::token)
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(Fcm)]
    fn fcm(&self, _device: &Device) -> FcmMessage {
        FcmMessage::notification("Invoice paid", format!("Invoice #{} is paid.", self.invoice_id))
    }
}

pub async fn notify(device: &Device, invoice_id: i64) -> laravel::Result<()> {
    match notification::to(device).send(InvoicePaid { invoice_id }).await {
        Err(error) if is_unregistered(&error) => {
            // Delete the device's token by its `id`...

            Ok(())
        }
        result => result,
    }
}

fn is_unregistered(error: &laravel::Error) -> bool {
    error
        .chain()
        .find_map(|source| source.downcast_ref::<client::Error>())
        .and_then(client::Error::response)
        .is_some_and(|response| response.status() == 404)
}
```

`send` stops at the first message that fails, so when you handle errors, send to one device at a time, as `notify` does. A `400` for a token you stored can also mean the token was never valid; delete it too if your app sent garbage.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each FCM message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart, and it decides from the error whether another attempt can help:

- A refusal from FCM with a `4xx` status, other than `408`, `409`, and `429`, fails the job for good at once, without another attempt. A stale token's `404` is one.
- A `429`, a `5xx`, no response, and every `FcmError`, such as `TokenTimedOut`, fail the attempt, so the job retries, and after the third failure it fails for good.

Jobs that fail for good land in your failed jobs. A queued send can't tell your code which device failed, so a queued message to a stale token doesn't delete it. When you need to delete stale tokens, send as [Stale tokens](#stale-tokens) shows.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain the service account's private key or an access token. A refusal's message names the request's URL, which holds only your project ID, and quotes the start of FCM's reply. Keep secrets out of your own code's logs too: don't log the key file's contents, and treat registration tokens as personal data.
