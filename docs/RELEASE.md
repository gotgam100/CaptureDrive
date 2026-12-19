# CaptureDrive 배포 안내

## 처음 한 번만

1. **애플 공증 정보**: 애플 계정에서 앱 암호를 만들고 아래를 실행합니다. 암호는 맥 키체인에만 저장됩니다.

   ```bash
   xcrun notarytool store-credentials "capturedrive-notary" --apple-id "Apple ID 이메일" --team-id "팀ID"
   ```

2. **업데이트 서명 열쇠**: 앱은 이 열쇠로 서명한 파일만 설치합니다. `app/` 폴더에서 실행하고, 같은 암호를 키체인에도 넣습니다.

   ```bash
   npx tauri signer generate -w ~/.tauri/capturedrive-updater.key
   security add-generic-password -a "$USER" -s capturedrive-updater-key -w
   ```

   `~/.tauri/capturedrive-updater.key.pub`의 내용을 `app/src-tauri/tauri.conf.json`의 `plugins.updater.pubkey`에 넣습니다.
   **비밀 열쇠를 잃어버리면 이미 설치한 앱에 업데이트를 보낼 수 없으니 꼭 따로 보관하세요.** 저장소에는 넣지 않습니다.

## 새 버전 낼 때

1. `app/package.json`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`의 버전을 함께 올립니다.
2. `app/release-notes/<버전>.md`에 바뀐 점을 씁니다. 첫 줄은 제목, 그 아래는 `- ` 항목이고, `## English` 아래에 영어를 씁니다. 이 글이 앱의 업데이트 창에 나옵니다.
3. `app/` 폴더에서 실행합니다. 올리지 않고 만들기만 하려면 `--no-publish`를 붙입니다.

   ```bash
   APPLE_SIGNING_IDENTITY="Developer ID Application: 이름 (팀ID)" ./scripts/release.sh
   ```

## 자동 업데이트가 하는 일

- 앱을 켜고 5초 뒤 `releases/latest/download/latest.json`을 확인합니다. 저장소가 비공개면 읽을 수 없습니다.
- 새 버전이 있으면 바뀐 점을 보여 주고, '지금 설치'를 누르면 받아서 서명을 확인한 뒤 설치하고 다시 켭니다.
- 외장하드를 기록하는 중에는 설치하지 않습니다.
