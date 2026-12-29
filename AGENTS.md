# Working on OPOSSUM

- Keep changes focused. Reuse existing code and fixtures, and add regression coverage when behavior changes.
- Run the checks that exercise the affected path. Report the commands and outcomes in the PR, including any checks you could not run.
- Use `just` to see the development recipes. Use `just gui` for the desktop app and `just web` for the browser client. Run `cargo fmt --all -- --check` for Rust formatting, `cargo test -p <crate>` for focused Rust tests, and `just ci` when you need the repository CI checks locally.

## Before-and-after evidence in pull requests

Include a **Before and after** section in every PR. Compare the base revision and the proposed change using the same input and relevant settings. Label each result and explain what the reviewer should look for.

- For visible UI changes, prefer paired screenshots. Keep the viewport, zoom, model, and interaction state comparable. Use a short recording or a sequence of screenshots when the change involves motion.
- For CLI, API, simulation, and internal changes, use the clearest comparable evidence. Examples include terminal output, a test failing before and passing after, the same model run on both revisions, or a diagram showing the changed flow.
- For documentation or configuration changes, use a short excerpt, rendered preview, or focused diff that shows what changed.
- Embed or link the evidence in the PR. Use shareable fixtures and omit sensitive information. If a capture is blocked, explain why and include the closest available comparison.
