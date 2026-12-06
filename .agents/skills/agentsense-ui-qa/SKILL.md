---
name: agentsense-ui-qa
description: >-
  Visual and UX quality-assurance checklist for AgentSense v2 macOS desktop UI.
  Use whenever designing, modifying, or verifying AgentSense screens, layouts,
  copy clarity (ELI5 style), light/dark themes, or numeric consistency.
---

# AgentSense v2 UI & UX Visual QA Checklist

## Core Aesthetic & Comprehension Bar

1. **Fresh & Airy macOS Native Feel**: Crisp typography (SF Pro / system fonts), generous breathing room without dead empty wastelands, subtle surface hierarchy, clear primary focal point on first glance.
2. **Zero Jargon / ELI5 Explanations**: Every diagnosis or recommendation card must explain *what it is*, *why it matters*, and *what happens if you act* in plain language readable by a non-programmer.
3. **Subtraction-First Priority**: Lead with high-signal pruning/upgrade actions (bloat, token cost, security risk, official replacement available) rather than burying users in raw file trees or 50,000-item catalogs.

## Mandatory Visual & Functional Checks (Must Render & Inspect Screenshot)

Before declaring any UI milestone done, start the local Vite/Tauri dev server, render the actual UI, capture screenshots (both light and dark mode if supported, plus minimum window width `880px`), and inspect every screenshot with `read_file`:

1. **Zero Overlap / Clipping**: Status bars, drawers, sticky headers, and modals must never overlap or cover scrollable cards (regression guard against v1 StatusBar overlap bug).
2. **Zero Dead Whitespace**: Split panes and detail views must have intentional empty states or collapse cleanly—no half-screen blank voids.
3. **Single Source of Truth for Counts**: Verify that Agent count, Skill/Tool count, MCP count, Token totals, and Actionable Issue count match **100% identically** across header, cards, detail panel, and status bar.
4. **Interactive States Covered**: Verify loading/scanning, empty/cold-start, normal populated, error/no-API-key, and post-action feedback states.
5. **No Mock-Data Leaks in Production Paths**: Clearly separate preview mock fixtures from live Rust scan results.
