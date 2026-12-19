use std::{env, path::Path, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        swift();
    }
    tauri_build::build()
}

/// 맥의 훑어보기(Quick Look)를 부르는 Swift 코드를 정적 라이브러리로 묶는다.
fn swift() {
    println!("cargo:rerun-if-changed=swift/preview.swift");
    let out = env::var("OUT_DIR").unwrap();
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        _ => "x86_64",
    };
    let lib = Path::new(&out).join("libcdpreview.a");
    let ok = Command::new("xcrun")
        .args(["swiftc", "-O", "-parse-as-library", "-emit-library", "-static", "-module-name", "cdpreview"])
        .args(["-target", &format!("{arch}-apple-macosx13.0"), "swift/preview.swift", "-o"])
        .arg(&lib)
        .status()
        .expect("swiftc를 실행하지 못함")
        .success();
    assert!(ok, "Swift 코드를 빌드하지 못함");
    let sdk = Command::new("xcrun").args(["--show-sdk-path"]).output().unwrap().stdout;
    println!("cargo:rerun-if-changed=swift/smart.c");
    let obj = Path::new(&out).join("smart.o");
    let run = |c: &mut Command| assert!(c.status().expect("컴파일러를 실행하지 못함").success(), "smart.c를 빌드하지 못함");
    run(Command::new("xcrun").args(["clang", "-O2", "-Wall", "-target", &format!("{arch}-apple-macosx13.0"), "-c", "swift/smart.c", "-o"]).arg(&obj));
    run(Command::new("xcrun").args(["libtool", "-static", "-o"]).arg(Path::new(&out).join("libcdsmart.a")).arg(&obj));
    println!("cargo:rustc-link-lib=static=cdsmart");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-search=native={}/usr/lib/swift", String::from_utf8(sdk).unwrap().trim());
    println!("cargo:rustc-link-lib=static=cdpreview");
    for f in ["Foundation", "QuickLookThumbnailing", "ImageIO", "AVFoundation", "CoreGraphics", "CoreMedia", "UniformTypeIdentifiers", "IOKit", "CoreFoundation"] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
