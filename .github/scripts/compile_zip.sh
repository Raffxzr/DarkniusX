#!/bin/env bash
# shellcheck disable=SC2035

if [ -z "$GITHUB_WORKSPACE" ]; then
	echo "This script should only run on GitHub action!" >&2
	exit 1
fi

# Make sure we're on right directory
cd "$GITHUB_WORKSPACE" || {
	echo "Unable to cd to GITHUB_WORKSPACE" >&2
	exit 1
}

# Put critical files and folders here
need_integrity=(
	"mainfiles/system/bin"
	"mainfiles/libs"
	"mainfiles/META-INF"
	"mainfiles/service.sh"
	"mainfiles/post-fs-data.sh"
	"mainfiles/action.sh"
	"mainfiles/cleanup.sh"
	"mainfiles/uninstall.sh"
	"mainfiles/module.prop"
	"mainfiles/module.banner.jpg"
	"mainfiles/darkniusxApplist.json"
	"mainfiles/DarkniusX.apk"
)

# Version info
version="$(cat version)"
version_type="$(cat version_type | tr -d '\n\r ')"
version_code="$(git rev-list HEAD --count)"
release_code="$(git rev-list HEAD --count)-$(git rev-parse --short HEAD)-$version_type"
sed -i "s/version=.*/version=$version ($release_code)/" mainfiles/module.prop
sed -i "s/versionCode=.*/versionCode=$version_code/" mainfiles/module.prop

# Set Rust build profile from version_type
RUST_PROFILE="release"
if [ "$version_type" == "experimental" ]; then
    RUST_PROFILE="debug"
fi
echo "Using Rust build profile: $RUST_PROFILE"

mkdir -p mainfiles/libs/arm64-v8a
mkdir -p mainfiles/libs/armeabi-v7a
mkdir -p mainfiles/system/bin

[ -d "libs" ] && cp -r libs/* mainfiles/libs/ 2>/dev/null

# Collect Rust binaries based on RUST_PROFILE (debug / release)
cp archdaemon/target/aarch64-linux-android/$RUST_PROFILE/darkniusx-service mainfiles/libs/arm64-v8a/darkniusx-service 2>/dev/null || true
cp archdaemon/target/armv7-linux-androideabi/$RUST_PROFILE/darkniusx-service mainfiles/libs/armeabi-v7a/darkniusx-service 2>/dev/null || true
cp thermalcore/target/aarch64-linux-android/$RUST_PROFILE/rianixia-thermalcore mainfiles/libs/arm64-v8a/darkniusx-thermalcore 2>/dev/null || true
cp binprofiles/target/aarch64-linux-android/$RUST_PROFILE/darkniusx-profilesettings mainfiles/libs/arm64-v8a/darkniusx-profilesettings 2>/dev/null || true
cp sysdaemon/target/aarch64-linux-android/$RUST_PROFILE/darkniusx-appmonitoring mainfiles/libs/arm64-v8a/darkniusx-appmonitoring 2>/dev/null || true

cp thermalcore/target/armv7-linux-androideabi/$RUST_PROFILE/rianixia-thermalcore mainfiles/libs/armeabi-v7a/darkniusx-thermalcore 2>/dev/null || true
cp binprofiles/target/armv7-linux-androideabi/$RUST_PROFILE/darkniusx-profilesettings mainfiles/libs/armeabi-v7a/darkniusx-profilesettings 2>/dev/null || true
cp sysdaemon/target/armv7-linux-androideabi/$RUST_PROFILE/darkniusx-appmonitoring mainfiles/libs/armeabi-v7a/darkniusx-appmonitoring 2>/dev/null || true

# Other Files
cp darkniusxApplist.json mainfiles/
cp LICENSE mainfiles/ 2>/dev/null
cp NOTICE.md mainfiles/ 2>/dev/null

# Copy Manager APK
APK_PATH=$(find manager/app/build/outputs/apk/release -name "*.apk" | head -n 1)
APK_PATH_DEBUG=$(find manager/app/build/outputs/apk/debug -name "*.apk" | head -n 1)
if [ -n "$APK_PATH" ]; then
    cp "$APK_PATH" "mainfiles/DarkniusX.apk"
    echo "APK found at $APK_PATH and copied to mainfiles successfully."
elif [ -n "$APK_PATH_DEBUG" ]; then
    cp "$APK_PATH_DEBUG" "mainfiles/DarkniusX.apk"
    echo "APK found at $APK_PATH_DEBUG and copied to mainfiles successfully."
else
    echo "ERROR: No APK found!" >&2
    exit 1
fi

# Package output zip name
zipName="DarkniusX-$version-$release_code.zip"
echo "zipName=$zipName" >>"$GITHUB_OUTPUT"
artifactName="${zipName%.zip}"
echo "artifactName=$artifactName" >>"$GITHUB_OUTPUT"

# Generate sha256sum for integrity checkup
for file in "${need_integrity[@]}"; do
	bash .github/scripts/generatesha256.sh "$file"
done

# Zip the file
cd ./mainfiles || {
	echo "Unable to cd to ./mainfiles" >&2
	exit 1
}

zip -r9 ../"$zipName" * -x *placeholder* *.map .shellcheckrc
zip -z ../"$zipName" <<EOF
$version-$release_code
Build Date $(date +"%a %b %d %H:%M:%S %Z %Y")
EOF
