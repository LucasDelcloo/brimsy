# Plantilla para winget

Three manifests with placeholders (`<VERSION>`, `<SHA256_X64>`, `<SHA256_ARM64>`; the hashes are in the release's
`SHA256SUMS.txt`). Fill them in once a release is published, check them with `winget validate`, and submit them by
hand to `microsoft/winget-pkgs`. Nothing here is submitted automatically.
