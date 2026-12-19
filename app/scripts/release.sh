#!/bin/bash
# 배포용 CaptureDrive를 만들고 올린다. 순서: 시험, 서명한 유니버설 앱과 dmg, 애플 공증, 업데이트 파일 서명, GitHub Release
#   APPLE_SIGNING_IDENTITY="Developer ID Application: 이름 (팀ID)" ./scripts/release.sh [--no-publish]
# 처음 한 번 준비할 것은 docs/RELEASE.md에 있다.
set -euo pipefail
cd "$(dirname "$0")/.."

PUBLISH=1
[[ "${1:-}" == "--no-publish" ]] && PUBLISH=0
: "${APPLE_SIGNING_IDENTITY:?APPLE_SIGNING_IDENTITY에 Developer ID Application 인증서 이름을 넣어 주세요}"
PROFILE="${NOTARY_PROFILE:-capturedrive-notary}"
REPO="gotgam100/CaptureDrive"
KEY="${UPDATER_KEY:-$HOME/.tauri/capturedrive-updater.key}"

conf() { node -p "const c=require('./src-tauri/tauri.conf.json'); $1"; }
VERSION=$(conf c.version)
NOTES="release-notes/$VERSION.md"
[[ "$VERSION" == "$(node -p "require('./package.json').version")" ]] || { echo "✗ tauri.conf.json과 package.json의 버전이 달라요"; exit 1; }
grep -q "^version = \"$VERSION\"" src-tauri/Cargo.toml || { echo "✗ Cargo.toml의 버전이 달라요"; exit 1; }
[[ -f "$NOTES" ]] && grep -q '^## English' "$NOTES" || { echo "✗ $NOTES 에 바뀐 점을 한글과 영어로 써 주세요"; exit 1; }
[[ -f "$KEY" ]] || { echo "✗ 업데이트 서명 열쇠가 없어요: $KEY (docs/RELEASE.md)"; exit 1; }
[[ "$(conf c.plugins.updater.pubkey)" == "$(cat "$KEY.pub")" ]] || { echo "✗ tauri.conf.json의 pubkey가 $KEY.pub 과 달라요"; exit 1; }
if [[ $PUBLISH == 1 ]]; then
  [[ "$(gh repo view "$REPO" --json visibility --jq .visibility)" == "PUBLIC" ]] || { echo "✗ 저장소가 비공개라 앱이 업데이트를 받을 수 없어요"; exit 1; }
  ! gh release view "v$VERSION" --repo "$REPO" >/dev/null 2>&1 || { echo "✗ v$VERSION 은 이미 올라가 있어요"; exit 1; }
fi

echo "▶ 오픈소스 라이선스 모음"
python3 scripts/licenses.py

echo "▶ 시험"
(cd src-tauri && cargo test --release)

echo "▶ 서명한 유니버설 앱과 dmg"
export APPLE_SIGNING_IDENTITY
npx tauri build --target universal-apple-darwin --bundles app,dmg
BUNDLE=src-tauri/target/universal-apple-darwin/release/bundle
APP="$BUNDLE/macos/CaptureDrive.app"
DMG="$BUNDLE/dmg/CaptureDrive_${VERSION}_universal.dmg"
codesign --verify --deep --strict "$APP"
SIGNED=$(codesign -dv --verbose=2 "$APP" 2>&1)
[[ "$SIGNED" == *"Authority=Developer ID Application"* ]] || { echo "✗ Developer ID로 서명되지 않았어요"; exit 1; }

echo "▶ 애플 공증 (몇 분 걸려요)"
xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$DMG"
xcrun stapler staple "$APP"

echo "▶ 업데이트 파일"
OUT="dist-release/$VERSION"
mkdir -p "$OUT"
# 이름이 updater-로 시작하면 GitHub 파일 목록에서 설치용 dmg가 맨 위에 보인다.
FILE="updater-CaptureDrive_${VERSION}_universal.app.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$OUT/$FILE" -C "$BUNDLE/macos" CaptureDrive.app
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -s capturedrive-updater-key -w 2>/dev/null || true)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
npx tauri signer sign -f "$KEY" --app-version "$VERSION" "$OUT/$FILE" >/dev/null
cp "$DMG" "$OUT/"
node scripts/latest.mjs "$VERSION" "$OUT/$FILE" "$NOTES" "https://github.com/$REPO/releases/download/v$VERSION/$FILE" > "$OUT/latest.json"
{
  echo "**설치하려면 \`CaptureDrive_${VERSION}_universal.dmg\`를 받으세요.** 나머지 파일은 앱의 자동 업데이트가 쓰는 파일이에요."
  echo
  cat "$NOTES"
} > "$OUT/release-body.md"

if [[ $PUBLISH == 1 ]]; then
  gh release create "v$VERSION" --repo "$REPO" --title "CaptureDrive $VERSION" --notes-file "$OUT/release-body.md" \
    "$OUT/CaptureDrive_${VERSION}_universal.dmg" "$OUT/$FILE" "$OUT/$FILE.sig" "$OUT/latest.json"
  echo "✓ https://github.com/$REPO/releases/tag/v$VERSION"
else
  echo "✓ 올리지 않고 만들기만 했어요: $OUT"
fi
