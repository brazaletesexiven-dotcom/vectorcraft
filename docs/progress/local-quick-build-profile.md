# Local quick iteration build

The quick Cargo profile compiles workspace application code without optimization or LTO and applies light optimization to external dependencies. Debug information is omitted and incremental compilation is enabled. It is intended for UI validation, not final performance assessment. Release and nightly profiles retain their prior behavior.

The Windows build and package helpers accept VC_BUILD_PROFILE=quick. Binary paths and the build receipt explicitly record the profile; packaging refuses a receipt from another profile. The default remains release. The quick output directory is separate from release, preserving its artifacts and cache. No dependency versions, installer workflows or deployed program files are changed.
