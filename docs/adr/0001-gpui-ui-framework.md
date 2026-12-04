# ADR 0001: Use GPUI as the UI framework

- **Status**: Accepted
- **Date**: 2026-12-04

## Context

The PRD asks for a GPU-rendered, very fast Windows file explorer written in Rust, with no
web view. The candidate frameworks were GPUI (Zed's UI framework), Slint, egui, and
native Win32 through `windows-rs`.

## Decision

Use **GPUI 0.2.2** from crates.io, pinned with `gpui = "=0.2.2"` in the workspace.

## Reasons

- It is GPU-accelerated (DirectX on Windows) and designed for large, fast lists
  (`uniform_list`).
- It is Rust all the way down, which matches the PRD's pure-Rust goal.
- It is published on crates.io under Apache-2.0, so the licence is compatible with an MIT project.
- The API covers what this version needs: windows, focus, keyboard, click handlers, SVG icons,
  background executors, and clipboard.

## Consequences

- GPUI is pre-1.0 (PRD risk R1). Pinning the exact version prevents surprise breaks.
  Upgrades are a planned task, done in their own pull request with the full test checklist.
- GPUI has no built-in text input widget in this version. Vexlore implements a small
  keyboard-driven input (address, search, rename). Full IME support is a known gap.
- Accessibility (screen-reader support) is limited in GPUI (PRD R2). This must be tracked.
- The first build compiles a large dependency graph. The `[profile.dev.package."*"]`
  setting in `Cargo.toml` keeps dependencies optimised in debug builds to keep the UI fast.

## Alternatives considered

- **Slint**: mature widgets and accessibility story, but a licensing model that adds review
  work, and a custom DSL to learn.
- **egui**: simple and fast, but immediate-mode styling is harder to make look polished.
- **Raw Win32 with `windows-rs`**: most native, but the amount of `unsafe` code would break the
  PRD's rule that only one crate may use it.
