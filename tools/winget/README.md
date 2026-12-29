# Plantilla para winget

Three manifests with placeholders. Once a release is published, `./tools/winget.ps1 -Version X.Y.Z` fills them in with
the hashes of that release and checks them with `winget validate`. Submit the folder it names by hand to
`microsoft/winget-pkgs`. Nothing here is submitted automatically.
