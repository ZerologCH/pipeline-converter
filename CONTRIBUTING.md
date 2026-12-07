# Contributing to ZeroLog Pipeline Converter

Thank you for your interest in contributing to **ZeroLog Pipeline Converter** (`https://github.com/ZerologCH/pipeline-converter`).

## Principles

1. **Zero-upload / local-first:** All parsing, analysis, validation, and artifact generation must run strictly locally in the browser WebAssembly worker or offline CLI. Never add telemetry, analytics, external CDN scripts, or outbound network calls.
2. **Fail-closed on security loss:** Never silently drop authentication, TLS/mTLS, ACLs, secret handling, or security controls during conversion. Always surface explicit diagnostics.
3. **Never commit secrets or real configs:** Use only synthetic test fixtures with redacted/placeholder values.
4. **License:** All contributions are licensed under the [MIT License](./LICENSE).

## Running Tests Locally

```bash
cargo test --workspace
```

## Reporting Security Issues

Please see [SECURITY.md](./SECURITY.md) before opening a public issue for security-sensitive bugs.

Live instance: https://pipeline-converter.zerolog.ch/
