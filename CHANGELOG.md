# Changelog

All notable changes to this project will be documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Initial release scaffolding.
- Tauri 2 desktop shell with light/dark/system theme.
- Native image converter (PNG, JPEG, WebP, AVIF) with quality, resize, EXIF-strip controls.
- FFmpeg sidecar integration for video and audio with live progress and cancellation.
- Job queue with persistence, cancel/retry, restart-safe orphan detection.
- Drag-and-drop intake plus OS file picker.
- Built-in presets for web, archival, sharing, and mobile-friendly targets.
- Settings panel: theme, default output folder, onboarding replay.
- Onboarding dialog for first-run users.
- Reveal in OS file manager.
- Fully offline operation: no network calls at runtime.
