# Publish zepa-sdk 0.2.0 to crates.io

Owner-gated (Smith): crates.io account + API token. Nothing here is
published yet; first publish permanently claims the `zepa-sdk` name.

1. Smith: sign in at https://crates.io with GitHub, verify email.
2. Smith: Account Settings → API Tokens → New Token, scope
   `publish-new` + `publish-update`, name `zepa-sdk-publish`.
   Never paste the token in chat.
3. Add it as GitHub Actions secret `CARGO_REGISTRY_TOKEN` in
   `ZepaLang-Dev/zepa-sdk-rust` (Settings → Secrets → Actions).
4. Upload this tree to that repo main (Browser web UI), CI green
   (fmt/clippy/test).
5. Run Actions → "Publish to crates.io" (workflow_dispatch), or locally
   `cargo publish --dry-run` then `cargo publish`.
6. Verify https://crates.io/crates/zepa-sdk shows 0.2.0, docs.rs builds,
   then delete/rotate the token if desired and tag `v0.2.0`.
