# Contributing to WallDrop

Thanks for helping improve a small, useful desktop tool. Please open an issue before starting a large change; a focused fix with a clear reproduction is the easiest contribution to review.

## Set up

Follow the Windows prerequisites and build steps in [README.md](README.md#build-from-source). The maintained application is in `desktop/`: `frontend/` contains the UI and `src-tauri/src/` contains native behavior. Generated `ui/` and `target/` directories stay out of version control.

## Before opening a pull request

- Explain the problem, the resulting behavior and how you checked it.
- Run the verification commands in the README. Add a regression test when changing path validation, extraction, storage or queue behavior.
- Keep English and Vietnamese UI strings aligned. Check keyboard focus, long titles, narrow windows and reduced transparency when changing the UI.
- Keep downloaded content, local paths, logs, credentials and machine-specific screenshots out of commits and issue attachments.
- Never embed Steam accounts or API credentials. Provider integrations must use documented public access and maintain the existing host and archive validation boundaries.

Live tests download real content and are opt-in; do not make them a required PR check. Report the Windows version and test conditions when they are relevant.

Contributions are made under the repository's MIT license. Be respectful and keep discussions focused on improving the project.
