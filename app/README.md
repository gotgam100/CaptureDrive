# CaptureDrive

외장하드의 파일 목록과 작은 미리보기를 이 맥에 기록해 두고, 연결하지 않아도 파인더처럼 훑어보는 앱. 외장하드는 읽기만 한다.

## 구성

- `ui/`: 화면. 빌드 과정 없이 그대로 쓰는 HTML, CSS, JavaScript. `icons.js`는 직접 그린 외장하드 아이콘이다.
- 한글과 영어: 사용자가 읽는 문구는 모두 두 말을 나란히 적는다. 화면은 `ui/lang.js`의 `L('한글', 'English')`, Rust는 `tl!("한글", "English")`다. 한쪽이 빠지면 시험 `both_languages`가 실패한다. 고른 말은 화면의 `localStorage.lang`과, 메뉴바를 먼저 만들 때 읽는 `lang` 파일에 둔다. 권한을 묻는 문구는 `src-tauri/lproj/`에 있다.
- `src-tauri/src/lib.rs`: 기록, 검색, 메모, 태그, 미리보기 저장. 기록은 한 번에 한 드라이브씩 하고 나머지는 줄을 세운다(`Job.queue`). 드라이브는 볼륨 UUID로 구분하고, 이름이 같으면 뒤에 (2)를 붙인다.
- `src-tauri/src/update.rs`: 자동 업데이트. 새 버전은 공개 저장소의 최신 Release(`latest.json`)에서 찾고, 전용 열쇠로 서명한 파일만 설치한다. 알림 창은 `app.js`의 `drawUpdate`가 그린다. 배포는 `scripts/release.sh`, 준비할 것은 `../docs/RELEASE.md`에 있다.
- `src-tauri/src/menu.rs`: 맥 메뉴바. 누른 항목의 이름을 화면에 알리고 `app.js`의 `fromMenu`가 처리한다.
- `src-tauri/src/compare.rs`: 두 기록을 견준다. 같은 드라이브면 생김, 없어짐, 바뀜, 옮김이고, 다른 드라이브면 한쪽에만 있는 것, 둘 다 있는 것, 같은 자리인데 다른 것이다.
- `src-tauri/src/analyze.rs`: 드라이브마다 가장 최근 기록을 견줘 중복, 큰 파일, 한 곳에만 있는 파일을 찾는다. 크기와 해시가 같으면 이름이 달라도 같은 파일로 보고, 해시가 다르면 다른 파일로 본다. 해시가 없거나 압축하지 않는 형식(TGA, EXR, WAV 등)은 이름, 크기, 수정일이 모두 같아야 한다. 파일 이름 옆 중복 표시는 이름과 크기만 같고 내용은 확인하지 못한 것도 흐리게 보여 준다.
- `src-tauri/src/prints.rs`: 해시(앞뒤 64 KB씩 읽은 SHA-256의 앞 16바이트)와 촬영 정보. 목록과 미리보기를 담은 뒤에 채우고, 다시 기록할 때는 바뀐 파일만 읽는다. 찍은 위치는 읽지 않는다.
- `src-tauri/src/export.rs`: 요약(.md)과 파일 목록(.csv) 내보내기. 맥 안의 폴더에만 저장하고, 이미 있는 파일은 덮어쓰지 않는다.
- `src-tauri/src/platform.rs`, `src-tauri/swift/preview.swift`, `src-tauri/swift/smart.c`(켜져 있던 시간): 맥에만 해당하는 부분. 윈도우판은 이 부분을 새로 만든다.

## 기록이 있는 곳

`~/Library/Application Support/CaptureDrive/`

- `catalog.db`: 파일 목록
- `previews.db`: 미리보기(긴 변 512픽셀 JPEG), 해시와 촬영 정보
- `lang`: 고른 말(ko 또는 en)
- `user.db`: 파일 메모, 드라이브 메모, 태그, 드라이브의 제품 정보와 대표 이미지(예전 앱에서 옮겨 온 사진 포함)

처음 켤 때 예전 앱의 `~/Library/Application Support/외장하드목록/`을 복사해 온다. 원본은 바꾸지 않는다.

## 명령

```bash
npm install
npm run build                      # src-tauri/target/release/bundle/macos/CaptureDrive.app
cd src-tauri && cargo test
cargo run --release --example devserver <시험용 폴더>   # http://localhost:8799 에서 화면 확인
```
