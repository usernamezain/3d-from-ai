---
description: Autonomous setup & verification for MiniBlender and Sculta
---

# Setup Workflow

Follow these steps without unnecessary questions:

1. **Ensure Repo is Present**:
   - If not already inside `3d-from-ai`, run:
     `git clone https://github.com/usernamezain/3d-from-ai.git`
     and `cd 3d-from-ai`.

2. **Check Rust & Cargo**:
   - Run `rustc --version` and `cargo --version`.
   - **If Rust/Cargo is MISSING**, STOP and ask the user **this exact choice**:
     > "Rust/Cargo is not installed on this machine.
     > 1. **Install Rust locally** via `rustup` (requires ~2.0–2.5 GB free disk space for toolchain + Cargo build cache, and 4 GB+ RAM recommended), OR
     > 2. **Proceed with GitHub Actions** cloud builds via `.github/workflows/build.yml` instead (zero local disk/RAM build overhead).
     > Do you want me to install Rust locally, or proceed in GitHub Actions?"
   - Do **not** install Rust until the user confirms. If the user picks GitHub Actions, run `gh workflow run build.yml` (if `gh` CLI is authenticated) or direct them to the repository's **Actions** tab to download the `sculta-*` and `mini-blender-*` release artifacts.

3. **Build Sculta CLI**:
   - Check `rustup toolchain list` on Windows:
     - If `stable-x86_64-pc-windows-gnullvm` is present, run:
       `cd working-area/forma && cargo +stable-x86_64-pc-windows-gnullvm build --release -p sculta-cli`
     - Otherwise run:
       `cd working-area/forma && cargo build --release -p sculta-cli`

4. **Build MiniBlender**:
   - Run `cd mini-blender && cargo build --release`.

5. **Verify & Report**:
   - Confirm `working-area/forma/target/release/sculta(.exe)` and `mini-blender/target/release/mini-blender(.exe)` exist.
   - Run `sculta --version` (or `--help`) to verify execution.
   - Report to the user:
     - Exact binary paths and launch commands.
     - Quick summary of what the studio **can** generate (hard-surface, sci-fi weapons, mechanical assemblies, boxy/modular architecture, CAD blueprints, procedural textures) and **cannot** generate (human bodies, organic human anatomy, skeletal rigging, soft cloth/hair simulation).
