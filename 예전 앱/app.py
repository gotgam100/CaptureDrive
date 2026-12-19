"""다모여 외장하드를 터미널과 브라우저 없이 자체 창으로 연다. 앱 만들기: ./build_app.sh"""
import threading

import webview

import catalog


def main():
    catalog.init_db()
    server, url = catalog.make_server()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    webview.create_window("다모여 외장하드", url, width=1280, height=820, min_size=(760, 480), text_select=True)
    webview.start(private_mode=False)  # 큰 파일 찾기의 기준 크기를 다음 실행에도 기억한다.


if __name__ == "__main__":
    main()
