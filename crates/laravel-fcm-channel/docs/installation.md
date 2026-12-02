# Installation and Configuration

- [Introduction](#introduction)
- [Installation](#installation)
- [Configuration](#configuration)
    - [Credentials](#credentials)
    - [The project](#the-project)
    - [Overriding configuration in code](#overriding-configuration-in-code)

<a name="introduction"></a>
## Introduction

`laravel-fcm-channel` adds an `Fcm` notification channel to Laravel for Rust. It sends push notifications and data messages to Android, iOS, and web apps through Firebase Cloud Messaging's HTTP v1 API. A Google service account authorizes the requests: `gcp_auth` 0.12 signs and caches its OAuth tokens, and each message goes out as one typed request through the framework's HTTP client.

The channel sends messages; registering devices and receiving messages happen in your apps, with the Firebase SDKs.

The channel plugs into the framework's notifications. Read the framework's `notifications.md` guide first, especially its Package channels section.

<a name="installation"></a>
## Installation

Add the crate to your application:

```shell
cargo add laravel-fcm-channel
```

Then register its service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_fcm_channel::FcmServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(FcmServiceProvider);
});
```

The provider loads the [configuration](#configuration) and registers one shared service account, so the application fetches an access token once and reuses it until it expires. A notification uses the channel through a `#[via(Fcm)]` method, as [Writing Messages](sending.md) shows.

<a name="configuration"></a>
## Configuration

The channel reads these environment variables into the `FcmConfig` section:

| Variable | Field | Means | Default |
| --- | --- | --- | --- |
| `FCM_CREDENTIALS` | `credentials` | The path to a service account's JSON key file | Google's application default credentials |
| `FCM_PROJECT_ID` | `project_id` | The Firebase project to send through | The credentials' project |
| `FCM_API_URL` | `api_url` | The FCM API's base URL | `https://fcm.googleapis.com` |

```shell
FCM_CREDENTIALS="storage/firebase-service-account.json"
```

The channel loads the credentials and the project the first time it sends, not at boot. A missing or unreadable key file fails that send with `FcmError::Credentials`, and a project it can't determine with `FcmError::MissingProject`.

<a name="credentials"></a>
### Credentials

In the Firebase console, open *Project settings*, then *Service accounts*, and choose *Generate new private key*. Save the JSON file outside your web root, keep it out of version control, and set `FCM_CREDENTIALS` to its path. A relative path resolves against the directory the application runs in.

The key file holds a private key: anyone with it can send messages to your apps. `FcmConfig` holds only the file's path, and the channel never logs the file's contents or an access token.

Without `FCM_CREDENTIALS`, the channel uses Google's application default credentials, through `gcp_auth`. It looks for, in order:

1. The key file in the `GOOGLE_APPLICATION_CREDENTIALS` environment variable.
2. The credentials that `gcloud auth application-default login` saved, for development.
3. The metadata server, when the application runs on Google Cloud, such as Cloud Run or GKE, with a service account attached.
4. The account the `gcloud` command line tool is logged in as.

User credentials from the second and fourth options often don't name a project, so set `FCM_PROJECT_ID` with them.

Whichever account you use needs permission to send FCM messages, such as the *Firebase Cloud Messaging API Admin* role, and the project needs the *Firebase Cloud Messaging API* enabled.

<a name="the-project"></a>
### The project

Messages go to `https://fcm.googleapis.com/v1/projects/<project>/messages:send`. The project is `FCM_PROJECT_ID` when it's set, and otherwise the `project_id` in the credentials. Set `FCM_PROJECT_ID` when the credentials belong to another project than your Firebase project, or when they don't name one.

<a name="overriding-configuration-in-code"></a>
### Overriding configuration in code

`FcmServiceProvider` registers the section from the environment before your application's own configuration runs, so you can change a field in `src/app.rs`:

```rust,no_run
use laravel::Application;
use laravel_fcm_channel::{FcmConfig, FcmServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(FcmServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<FcmConfig>().project_id = Some("acme-production".to_owned());
    });
```

Read the section anywhere with `laravel::config().section::<FcmConfig>()`, or take a `Section<FcmConfig>` argument in a handler.
