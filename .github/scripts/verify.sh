#!/usr/bin/env bash

set -euo pipefail

if [ -z "${GITHUB_WORKSPACE:-}" ]; then
	echo "❌ Error: This script should only run on GitHub Actions!" >&2
	exit 1
fi

cd "$GITHUB_WORKSPACE" || {
	echo "❌ Error: Unable to cd to GITHUB_WORKSPACE" >&2
	exit 1
}

readonly GRADLE_FILE="manager/app/build.gradle.kts"
readonly VERSION_RS_FILE="archdaemon/src/version.rs"
# All Rust binary projects except thermalcore (kept independent).
readonly CARGO_TOMLS=(
	"archconfig/Cargo.toml"
	"archdaemon/Cargo.toml"
	"sysdaemon/Cargo.toml"
	"binprofiles/Cargo.toml"
	"zygisk_spoof/Cargo.toml"
)

[ -f "version" ] || { echo "❌ Error: 'version' file not found!"; exit 1; }
[ -f "version_type" ] || { echo "❌ Error: 'version_type' file not found!"; exit 1; }

readonly VERSION=$(cat version)
readonly VERSION_TYPE=$(cat version_type)
readonly VERSION_CODE=$(git rev-list HEAD --count)
readonly SHORT_HASH=$(git rev-parse --short HEAD)
readonly RELEASE_CODE="${VERSION_CODE}-${SHORT_HASH}-${VERSION_TYPE}"
readonly FULL_VERSION="${VERSION} (${RELEASE_CODE})"

echo "Starting version injection..."
echo "Target Version: $FULL_VERSION"
echo "Version Code  : $VERSION_CODE"

sed -i "s/versionCode =.*/versionCode = $VERSION_CODE/" "$GRADLE_FILE"
sed -i "s/versionName =.*/versionName = \"$FULL_VERSION\"/" "$GRADLE_FILE"

# Checked-in Cargo.toml files default to 1.0.0; CI injects the release version here.
# Cargo manifests require 3-part SemVer (MAJOR.MINOR.PATCH), so pad 2-part versions like "1.2" to "1.2.0".
CARGO_VERSION="$VERSION"
if [[ "$CARGO_VERSION" =~ ^[0-9]+\.[0-9]+$ ]]; then
	CARGO_VERSION="${CARGO_VERSION}.0"
fi
for cargo_toml in "${CARGO_TOMLS[@]}"; do
	sed -i "s/^version = .*/version = \"$CARGO_VERSION\"/" "$cargo_toml"
done

# Embed the full version in archdaemon for the module.prop check.
sed -i "s|pub const FULL_VERSION: &str = \".*\";|pub const FULL_VERSION: \&str = \"$FULL_VERSION\";|" "$VERSION_RS_FILE"

echo "✅ Injection complete! Verifying changes:"
echo "---------------------------------------------------"

grep -H "versionCode" "$GRADLE_FILE"
grep -H "versionName" "$GRADLE_FILE"
for cargo_toml in "${CARGO_TOMLS[@]}"; do
	grep -H "^version" "$cargo_toml"
done
grep -H "FULL_VERSION" "$VERSION_RS_FILE"
echo "---------------------------------------------------"
