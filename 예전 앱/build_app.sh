#!/bin/zsh
# 다모여 외장하드.app 을 만든다. 결과물: dist/다모여 외장하드.app
set -e
cd "$(dirname "$0")"
PY=.venv/bin/python
# 챕터분량체커와 쓰는 도구가 같아서, 있으면 그것을 함께 쓴다.
[ -x $PY ] || PY=../../etc/chapter-volume-checker/.venv/bin/python
if [ ! -x $PY ]; then
  PY=.venv/bin/python
  python3 -m venv .venv
  $PY -m pip install -q pymupdf pywebview pyinstaller
fi
[ -f icon.icns ] || $PY make_icon.py icon.icns
rm -rf build dist
# 실행 파일 이름은 영문이어야 코드 서명이 된다. 화면에 보이는 이름만 한글로 바꾼다.
$PY -m PyInstaller --noconfirm --windowed --name DriveCatalog \
  --icon icon.icns --add-data "index.html:." \
  --osx-bundle-identifier com.local.drivecatalog \
  app.py
APP=dist/DriveCatalog.app
INFO=$APP/Contents/Info.plist
plutil -replace CFBundleDisplayName -string "다모여 외장하드" $INFO
plutil -replace CFBundleName -string "다모여 외장하드" $INFO
plutil -replace CFBundleShortVersionString -string "1.0" $INFO
plutil -replace CFBundleLocalizations -json '["ko"]' $INFO
plutil -replace NSRemovableVolumesUsageDescription -string "외장하드에 있는 파일의 이름, 용량, 수정일을 읽어 목록으로 기록합니다." $INFO
xattr -cr $APP
codesign --force --deep -s - $APP
mv $APP "dist/다모여 외장하드.app"
rm -rf build DriveCatalog.spec dist/DriveCatalog
echo "완료: dist/다모여 외장하드.app  (응용 프로그램 폴더로 옮겨서 쓰세요)"
