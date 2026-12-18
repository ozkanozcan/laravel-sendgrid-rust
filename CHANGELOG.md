# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.3] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.2] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.1] - 2026-12-02

### Changed

- README states that this is a community package, not an official Laravel package, and links to the full list of OzSuite packages.

## [0.1.0] - 2026-12-02

First release, a Rust counterpart of `s-ichikawa/laravel-sendgrid-driver` and `symfony/sendgrid-mailer`.

### Added

- `sendgrid` mail driver for Laravel Rust (`MAIL_MAILER=sendgrid`) and `SendGridServiceProvider`.
- Framework-independent `SendGridClient` and `Mail` for SendGrid's v3 Mail Send API.
- Display names, cc, bcc, reply-to, text and HTML bodies, attachments, inline (CID) images, headers and tags.
- `Options`: dynamic templates, categories, custom args, `send_at`, `batch_id`, `asm`, IP pool, mail and tracking
  settings, sandbox mode and raw extra fields.
- EU data residency through `SENDGRID_ENDPOINT`, API errors that fail queued mail without retries on permanent 4xx.
