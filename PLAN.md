# Calendar — Plan

MVP: M0–M6 — Spacecraft Software edition of Calinator

## M0 — Hard fork

- [x] P-001 Point the updater, install script, flake and README at this repository
- [x] P-002 Add CREDITS.md and move the PKGBUILD to packaging/
- [x] P-003 Leave the GitHub fork network

## M1 — Safety fixes

- [x] P-004 Update from this repository only
- [x] P-005 Restore the terminal on signals
- [x] P-006 Refuse unknown flags and require --scope on repeating events

## M2 — Licensing and project files

- [x] P-007 REUSE layout and SPDX headers
- [x] P-008 NOTICE, CONTRIBUTING, SECURITY, AGENTS.md, SKILL.md
- [x] P-009 Confirm the assurance category: B (maintainer, 2026-12-31)

## M3 — Command line

- [x] P-010 JSON envelope, errors, exit codes, schema, describe, MCP

## M4 — Themes

- [x] P-011 Steelbore palettes and system theme resolution

## M5 — Protocols and accessibility

- [x] P-012 Terminal protocols and their override
- [x] P-013 Accessible mode and undo in text fields
- [ ] P-014 Check accessible mode with a screen reader (later: the maintainer deferred it on 2027-01-01)

## M6 — Manual, packaging, CI

- [x] P-015 Texinfo manual
- [x] P-016 Guix, Nix and Arch package files
- [x] P-017 CI gates for licenses, line ends, shell and release tests
- [ ] P-018 Put source hashes in the package files at the first release
## M7 — Category B records

- [x] P-019 Requirements (Texinfo) and a traceability matrix in CI (Standard §20, §21)
- [ ] P-020 Resource budgets and public interface document (§22, §23)
- [ ] P-021 Trust-path dependency review and an SBOM per release (§24)
- [ ] P-022 Baselines, anomaly records and COMPLIANCE.md (§19.5, §25)
- [ ] P-023 Category A evidence for credentials and installation: fuzzing, every direct dependency
