# debug

Capture expected and observed behavior. Prefer a small reproduction or a targeted existing check. Follow the actual data or control path until an observation distinguishes the likely cause from plausible alternatives. Record the confirmed cause with `axiom specify <id> --root-cause <observation> --root-cause-source path:line`, citing the inspected implementation or reproduction test. Label uncertain causes as hypotheses. Add a regression check when appropriate and record any verification limitation in the quality review.
