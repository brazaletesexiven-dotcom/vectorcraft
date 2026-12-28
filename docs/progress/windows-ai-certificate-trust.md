# Windows image API connection correction

This local experimental candidate keeps the approved RISO printing backend, compact print layout, icon artwork and engine/UI source unchanged. The shared library revision changes only the Windows image API TLS trust configuration and its dependency feature, plus a progress note.

The image client now uses Windows certificate validation. Chain and hostname checks, the fixed HTTPS origin, redirect prohibition and request timeouts remain active. No certificate is installed, no real credential is read, and no generation request is used in diagnostics.

The earlier unauthenticated comparison rejected the bundled-root configuration with UnknownIssuer and reached HTTP 401 through the Windows verifier. The corrected production adapter will be checked with a deliberately invalid synthetic credential. Credential validity and account/model/SVG access require operator verification in the new portable.

The application test baseline at 8052c36ce7 passed 7 AI engine, 90 print-dialog and 14 icon tests. Those application implementations are unchanged by this TLS-only correction. Standalone print library tests remain blocked as recorded in the previous candidate. New adapter test, lint, transport-probe and build results are recorded separately in the local build receipt.
