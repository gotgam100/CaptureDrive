#!/bin/zsh
# 더블클릭하면 실행된다. 열린 터미널 창을 닫으면 프로그램이 꺼진다.
cd "$(dirname "$0")" && exec python3 catalog.py
