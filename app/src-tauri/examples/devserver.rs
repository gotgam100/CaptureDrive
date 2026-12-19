//! 개발용. 앱과 같은 화면과 기능을 브라우저에서 연다: cargo run --example devserver <기록 폴더> [예전 기록 폴더]
use capturedrive_lib::Core;
use std::{env, fs};
use tiny_http::{Header, Method, Response, Server};

fn main() {
    let a: Vec<String> = env::args().collect();
    let core = Core::new(a[1].clone().into(), a.get(2).map(Into::into)).unwrap();
    core.watch();
    let server = Server::http("127.0.0.1:8799").unwrap();
    for mut req in server.incoming_requests() {
        let core = core.clone();
        std::thread::spawn(move || {
            let url = req.url().split('?').next().unwrap().to_string();
            let mut body = String::new();
            req.as_reader().read_to_string(&mut body).unwrap();
            let (code, kind, data) = if req.method() == &Method::Post {
                let v: serde_json::Value = serde_json::from_str(&body).unwrap();
                match core.api(v["cmd"].as_str().unwrap(), &v["args"]) {
                    Ok(v) => (200, "application/json", v.to_string().into_bytes()),
                    Err(e) => (409, "text/plain; charset=utf-8", e.into_bytes()),
                }
            } else if let Some(p) = url.strip_prefix("/preview/") {
                core.image(p).map_or((404, "text/plain", vec![]), |j| (200, "image/jpeg", j))
            } else {
                let name = if url == "/" { "index.html" } else { url.trim_start_matches('/') };
                let kind = if name.ends_with("js") { "text/javascript" } else if name.ends_with("css") { "text/css" } else { "text/html" };
                let ok = ["index.html", "app.js", "lang.js", "icons.js", "style.css", "icon.png"].contains(&name);
                if ok { (200, kind, fs::read(format!("{}/../ui/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()) } else { (404, "text/plain", vec![]) }
            };
            let h = Header::from_bytes("Content-Type", kind).unwrap();
            let _ = req.respond(Response::from_data(data).with_status_code(code).with_header(h));
        });
    }
}
