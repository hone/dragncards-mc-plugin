# Tasks: Automated New-Pack Ingestion Audit & Intake Skill (`004-new-pack-audit`)

## Checklist

- [x] **Task 1: Implement pure audit engine, pack resolution, allowlists, and report formatting**
  - **Files:** `src/audit.rs`
  - **Done when:** `cargo test --lib audit` and `cargo test --test new_pack_audit_contract inv1 inv2 inv3 inv4 inv5 inv6 inv7` pass.

- [x] **Task 2: Implement `dragncards-mc audit` CLI shell**
  - **Files:** `src/cli/audit.rs`
  - **Done when:** `cargo run -- audit --offline --pack 64 --cards --strict` exits `0`, `cargo run -- audit --offline --pack 63 --cards` exits `0` with expected Elektra findings, and `cargo run -- audit --offline --pack 63 --strict` exits `1`.

- [x] **Task 3: Create repo-local `.agents/skills/pack-intake/SKILL.md`**
  - **Files:** `.agents/skills/pack-intake/SKILL.md`
  - **Done when:** `cargo test --test new_pack_audit_contract` passes 8/8 tests.

- [x] **Task 4: Full verification suite & pre-review gate**
  - **Files:** `src/audit.rs`, `src/cli/audit.rs`, `.agents/skills/pack-intake/SKILL.md`
  - **Done when:** `rustfmt --edition 2021 --check`, `cargo clippy --all-targets` (0 warnings on touched files), `cargo test`, and `gwen verify-skills AGENTS.md docs/` pass.
