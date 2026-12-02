# Failures and Errors

- [Introduction](#introduction)
- [Finding a Web Push error](#finding-a-web-push-error)
- [Errors](#errors)
- [Deleting gone subscriptions](#deleting-gone-subscriptions)
- [Queued deliveries](#queued-deliveries)
- [What errors never contain](#what-errors-never-contain)

<a name="introduction"></a>
## Introduction

The channel reports every failure as a `WebPushError`. Some failures happen before anything is sent, such as a message over the [payload limit](sending.md#limits-checked-before-sending) or a missing private key. Others come from the push service, such as a subscription the browser dropped. The application's boot fails with the same type when the VAPID keys are wrong.

<a name="finding-a-web-push-error"></a>
## Finding a Web Push error

`notification::to(..).send(..)` returns a `laravel::Error`, which holds the `WebPushError` in its chain of causes. Find it with `chain` and `downcast_ref`:

```rust
use laravel_webpush_channel::WebPushError;

fn web_push_error(error: &laravel::Error) -> Option<&WebPushError> {
    error.chain().find_map(|source| source.downcast_ref())
}

fn is_gone(error: &laravel::Error) -> bool {
    matches!(web_push_error(error), Some(WebPushError::SubscriptionGone { .. }))
}
```

`WebPushError` is `#[non_exhaustive]`, so a `match` on it needs a `_` arm.

<a name="errors"></a>
## Errors

| Variant | When | Sending again | What to do |
| --- | --- | --- | --- |
| `MissingPrivateKey` | A send ran without `WEBPUSH_VAPID_PRIVATE_KEY` | Fails until you configure the key | Set the variable |
| `MissingSubject` | A send ran without `WEBPUSH_SUBJECT` | Fails until you configure the subject | Set it to a `mailto:` or `https:` URL that reaches you |
| `InvalidPrivateKey` | The private key isn't URL-safe base64 without padding, doesn't decode to 32 bytes, or isn't a valid P-256 scalar. The boot fails with it | The application doesn't start | Generate a new pair, as [Generating VAPID keys](installation.md#generating-vapid-keys) shows. Its source says which of the three problems it is |
| `KeyMismatch` | `WEBPUSH_VAPID_PUBLIC_KEY` doesn't belong to the private key. The boot fails with it | The application doesn't start | Set both keys from the same pair |
| `InvalidMessage { problems }` | The message breaks a [limit](sending.md#limits-checked-before-sending). Nothing was sent | Fails the same way | Fix the message. `problems` lists each problem |
| `Encryption(source)` | The message couldn't be encrypted or signed for the subscription: its endpoint isn't an `http` or `https` URL, its `p256dh` isn't a URL-safe base64 P-256 public key, or its `auth` isn't 16 bytes of URL-safe base64. Nothing was sent | Fails the same way | The stored subscription is malformed. Delete it, and check how your frontend posts subscriptions |
| `SubscriptionGone { status }` | The push service answered `404` or `410`: the subscription no longer exists | Fails the same way | [Delete the subscription](#deleting-gone-subscriptions) |
| `Rejected { status, body }` | The push service answered with another non-`2xx` status. `body` holds the first 200 characters of its reply | Fails the same way for a `4xx` other than `408`, `409`, and `429`. May succeed for those three and for a `5xx` | Read the status and body. A `401` or `403` usually means the subscription was made with another VAPID public key; a `413` means the body was too large; a `429` means you're sending too fast |
| `Unreachable { timed_out }` | No response arrived. `timed_out` is `true` when the request ran out of time rather than failing to connect | May succeed | Retry later. A [queued delivery](#queued-deliveries) retries on its own |

The framework's HTTP client gives each request 30 seconds by default, so `Unreachable { timed_out: true }` means the push service didn't answer in that time. Configure the client as the framework's `http-client.md` guide describes to change it.

<a name="deleting-gone-subscriptions"></a>
## Deleting gone subscriptions

When a send fails with `SubscriptionGone`, delete the subscription, so later notifications don't try it again. Send with `send` rather than `queue` so your code sees the error, and run that code from a queued job of your own (see the framework's `queues.md` guide) when the request shouldn't wait for the push service:

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_webpush_channel::{Subscription, WebPush, WebPushError, WebPushMessage};

pub struct PushSubscription {
    pub id: i64,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

impl Receives<WebPush> for PushSubscription {
    fn route(&self) -> Option<Subscription> {
        Some(Subscription::new(&self.endpoint, &self.p256dh, &self.auth))
    }
}

pub struct InvoicePaid {
    pub invoice_id: i64,
}

#[notification]
impl InvoicePaid {
    #[via(WebPush)]
    fn web_push(&self, _subscription: &PushSubscription) -> WebPushMessage {
        WebPushMessage::new(format!("Invoice #{} is paid", self.invoice_id))
    }
}

pub async fn notify(subscription: &PushSubscription, invoice_id: i64) -> laravel::Result<()> {
    match notification::to(subscription).send(InvoicePaid { invoice_id }).await {
        Err(error) if is_gone(&error) => {
            // Delete the stored subscription by its `id`...

            Ok(())
        }
        result => result,
    }
}

fn is_gone(error: &laravel::Error) -> bool {
    error
        .chain()
        .any(|source| matches!(source.downcast_ref(), Some(WebPushError::SubscriptionGone { .. })))
}
```

A `SubscriptionGone` error never names the subscription, because the endpoint is a secret, so delete the subscription from the code that sent to it, where you know which one it was. `send` stops at the first message that fails, so when you handle errors, send to one subscription at a time, as `notify` does.

<a name="queued-deliveries"></a>
## Queued deliveries

`notification::to(..).queue(..)` sends each Web Push message from its own job. The framework gives that job three attempts, 10 seconds and then 60 seconds apart, and retries every `WebPushError` the channel returns while sending. A package channel can end its delivery at the first attempt only with a `4xx` error from the framework's own HTTP client, and the channel never returns that error, because its message names the subscription's endpoint. So `SubscriptionGone`, `Encryption`, and a `4xx` `Rejected` are retried too, even though they fail the same way on every attempt. The push service receives a refused message three times, and the job fails for good about 70 seconds after the first attempt and lands in your failed jobs.

A queued send can't tell your code which subscription failed, so a queued message to a gone subscription isn't deleted on its own. When you need to delete gone subscriptions, send as [Deleting gone subscriptions](#deleting-gone-subscriptions) shows.

Messages that break a limit never reach the queue: `queue` runs the [checks](sending.md#limits-checked-before-sending) before it dispatches the job, and returns `InvalidMessage` right away.

<a name="what-errors-never-contain"></a>
## What errors never contain

Errors, logs, and `Debug` output never contain the VAPID private key, a subscription's endpoint, or its keys. `Unreachable` keeps only whether the request timed out, because the HTTP client's own error names the endpoint. `Encryption` keeps only which part of the subscription is malformed, because the decoders' errors quote bytes of the keys. Keep it that way in your own code: don't log a `Subscription`'s JSON, or the endpoint you stored.
