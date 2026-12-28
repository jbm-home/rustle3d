#!/usr/bin/env bash
# Writes the winget manifests of one release (spec 55) into <out>:
#   packaging/winget/manifests.sh <version> <installer url> <sha256> <out>
# The release workflow sends them to microsoft/winget-pkgs with wingetcreate.
# The installer is Inno Setup's (packaging/windows/rustle3d.iss): winget
# runs it silently; /CURRENTUSER and /ALLUSERS pick the scope, as the
# installer lets the user choose.
set -euo pipefail
[ $# -eq 4 ] || { echo "usage: $0 <version> <installer url> <sha256> <out>" >&2; exit 2; }
version="$1" url="$2" sha="$3" out="$4"
id=Rustle3D.Rustle3D
manifest=1.12.0
schema=https://aka.ms/winget-manifest
mkdir -p "$out"
cat > "$out/$id.yaml" <<YAML
# yaml-language-server: \$schema=$schema.version.$manifest.schema.json
PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $manifest
YAML
cat > "$out/$id.installer.yaml" <<YAML
# yaml-language-server: \$schema=$schema.installer.$manifest.schema.json
PackageIdentifier: $id
PackageVersion: $version
Platform:
- Windows.Desktop
MinimumOSVersion: 10.0.0.0
InstallerType: inno
UpgradeBehavior: install
ProductCode: '{5E0C6E2B-7D3A-4F61-9B5C-2A8E4C1F0D73}_is1'
ReleaseDate: $(date -u +%F)
Dependencies:
  PackageDependencies:
  - PackageIdentifier: Microsoft.VCRedist.2015+.x64
Installers:
- Architecture: x64
  Scope: user
  InstallerUrl: $url
  InstallerSha256: $sha
  InstallerSwitches:
    Custom: /CURRENTUSER
- Architecture: x64
  Scope: machine
  InstallerUrl: $url
  InstallerSha256: $sha
  InstallerSwitches:
    Custom: /ALLUSERS
ManifestType: installer
ManifestVersion: $manifest
YAML
cat > "$out/$id.locale.en-US.yaml" <<YAML
# yaml-language-server: \$schema=$schema.defaultLocale.$manifest.schema.json
PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: The Rustle3D authors
PublisherUrl: https://app.rustle3d.com
PublisherSupportUrl: https://github.com/jbm-home/rustle3d/issues
PackageName: Rustle3D
PackageUrl: https://app.rustle3d.com
License: GPL-3.0-or-later
LicenseUrl: https://github.com/jbm-home/rustle3d/blob/v$version/LICENSE
Copyright: Copyright (C) 2026 the Rustle3D authors
ShortDescription: Draft sewing patterns, sew them and drape them on a body in 3D.
Description: |-
  Rustle3D is a garment design app: draft sewing patterns in 2D, sew their
  pieces together and drape the garment on a body, with cloth that falls
  and folds in real time. It comes with ready-made garments, bodies of every
  size, fabrics and trims, photo renders, tech packs and pattern exports,
  and a command-line tool and MCP server for AI agents.
Tags:
- sewing
- pattern
- garment
- fashion
- 3d
- cloth-simulation
ReleaseNotesUrl: https://github.com/jbm-home/rustle3d/releases/tag/v$version
ManifestType: defaultLocale
ManifestVersion: $manifest
YAML
