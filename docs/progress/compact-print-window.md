# Compact print window presentation

The proposed print window keeps the existing parameter keys and print settings. Copies,
collation and reverse order share a wrapping row; paper dimensions and placement fields
are paired. Media and Options use the framework's framed groups. Tiling-only rows appear
when their corresponding mode is selected.

The PPD selector moves to the header. Direct PDF submission remains the same option,
under Advanced. The shared print dialog proposal adds an opt-in compact sections layout
with a smaller preview and a driver setup action in the footer. It retains the existing
held Print and Done results and the existing native driver setup request.

This is an experimental presentation change based on v0.27.0. It does not change the
printing backend, paper negotiation, page scale, resolution, copies or driver preferences.
It is separate from the proposed Windows GDI compatibility work.

Implementation uses the project's existing controls, labels, theme tokens and bindings.
No reference screenshots, product assets, fonts or sampled colours are included.

Validation so far: Rust formatting/syntax and whitespace checks. Compilation, existing
print dialog tests, keyboard/focus checks, accessibility tree and rendered appearance
remain pending on a Windows runner with the proposed shared component revision. The
application change requires that revision before it can compile. No physical printing
is part of these checks.
