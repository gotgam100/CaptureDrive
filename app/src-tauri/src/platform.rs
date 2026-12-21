//! 운영체제와 맞닿는 부분. 윈도우판은 같은 이름의 함수를 따로 만든다.
use crate::{clean, Res};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::{c_char, CString};
use std::io::{Cursor, Read};
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const PX: isize = 512;
const PRV_MAX: u64 = 64 << 20; // 한글 문서의 첫 쪽 그림은 이보다 클 수 없다.

#[derive(Clone, Debug)]
pub struct Volume {
    pub uuid: String,
    pub name: String,
    pub mount: PathBuf,
    /// 화면에 보여 줄 제품 정보: product, kind, bus, format, hours(켜져 있던 시간). 알아낸 것만 들어 있다.
    pub info: Value,
    /// 지금의 (전체, 사용한 용량)
    pub usage: Option<(i64, i64)>,
}

#[derive(Default)]
pub struct Preview {
    pub jpeg: Option<Vec<u8>>,
    pub w: i64,
    pub h: i64,
    pub seconds: f64,
}

extern "C" {
    fn cd_preview(path: *const c_char, kind: i32, px: isize, timeout: f64, len: *mut isize, w: *mut isize, h: *mut isize, seconds: *mut f64) -> *mut u8;
    fn cd_facts(path: *const c_char, kind: i32, timeout: f64, len: *mut isize) -> *mut u8;
    fn cd_shrink(bytes: *const u8, count: isize, px: isize, len: *mut isize) -> *mut u8;
    fn cd_free(p: *mut u8);
    fn cd_hours(bsd: *const c_char) -> i64;
}

fn take(p: *mut u8, len: isize) -> Option<Vec<u8>> {
    if p.is_null() {
        return None;
    }
    // 안전: Swift가 len바이트를 할당해 넘긴 주소이고, 복사한 뒤 같은 쪽에서 푼다.
    unsafe {
        let v = std::slice::from_raw_parts(p, len as usize).to_vec();
        cd_free(p);
        Some(v)
    }
}

/// 한글 문서는 파일 안에 첫 쪽 그림을 담고 있다. 한컴오피스가 없어도 나온다.
fn hangul(path: &Path, ext: &str) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    if ext == "hwp" {
        cfb::open(path).ok()?.open_stream("/PrvImage").ok()?.take(PRV_MAX).read_to_end(&mut data).ok()?;
    } else {
        let mut z = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
        let name = z.file_names().find(|n| n.starts_with("Preview/PrvImage")).map(String::from)?;
        z.by_name(&name).ok()?.take(PRV_MAX).read_to_end(&mut data).ok()?;
    }
    let mut len = 0;
    take(unsafe { cd_shrink(data.as_ptr(), data.len() as isize, PX, &mut len) }, len)
}

/// 사용자가 고른 사진을 대표 이미지 크기로 줄인다.
pub fn shrink(data: &[u8]) -> Option<Vec<u8>> {
    let mut len = 0;
    take(unsafe { cd_shrink(data.as_ptr(), data.len() as isize, 1024, &mut len) }, len)
}

pub fn preview(path: &Path, kind: i64) -> Preview {
    let ext = crate::ext(&path.to_string_lossy());
    if ext == "hwp" || ext == "hwpx" {
        // 망가진 문서 하나 때문에 기록 전체가 멈추지 않게 한다.
        if let Ok(Some(j)) = std::panic::catch_unwind(|| hangul(path, &ext)) {
            return Preview { jpeg: Some(j), ..Default::default() };
        }
    }
    let Ok(c) = CString::new(path.as_os_str().as_bytes()) else { return Preview::default() };
    let (mut len, mut w, mut h, mut seconds) = (0, 0, 0, 0.0);
    let p = unsafe { cd_preview(c.as_ptr(), kind as i32, PX, 15.0, &mut len, &mut w, &mut h, &mut seconds) };
    Preview { jpeg: take(p, len), w: w as i64, h: h as i64, seconds }
}

/// 사진과 영상에 적힌 촬영 정보(JSON). at, cam, lens, iso, f, t, mm, codec, fps, w, h 가운데 있는 것만 들어 있다.
pub fn facts(path: &Path, kind: i64) -> Option<String> {
    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut len = 0;
    take(unsafe { cd_facts(c.as_ptr(), kind as i32, 5.0, &mut len) }, len).and_then(|v| String::from_utf8(v).ok())
}

/// 장치 번호. 외장하드가 빠졌거나 같은 자리에 다른 디스크가 연결됐는지 알아본다.
pub fn device(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.dev())
}

/// 제품 이름과 종류. 케이스에 따라 일부 값은 나오지 않는다.
fn read_product(disk: &str) -> Option<(String, &'static str)> {
    fn has(v: &plist::Value, disk: &str) -> bool {
        match v {
            plist::Value::Array(a) => a.iter().any(|v| has(v, disk)),
            plist::Value::Dictionary(d) => d.get("BSD Name").and_then(|v| v.as_string()) == Some(disk) || d.values().any(|v| has(v, disk)),
            _ => false,
        }
    }
    let out = Command::new("/usr/sbin/ioreg").args(["-a", "-l", "-r", "-c", "IOBlockStorageDevice"]).output().ok()?;
    let all = plist::Value::from_reader(Cursor::new(out.stdout)).ok()?.into_array()?;
    let found = all.iter().find(|v| has(v, disk))?.as_dictionary()?;
    let about = found.get("Device Characteristics")?.as_dictionary()?;
    let text = |k: &str| about.get(k).and_then(|v| v.as_string()).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let (vendor, product) = (text("Vendor Name"), text("Product Name"));
    let name = if product.to_lowercase().starts_with(&vendor.to_lowercase()) { product } else { format!("{vendor} {product}").trim().into() };
    let kind = match text("Medium Type").as_str() {
        "Solid State" => "SSD",
        "Rotational" => "HDD",
        _ => "",
    };
    Some((name, kind))
}

/// 바깥쪽이 None이면 이번에 알아보지 못한 것이고, 안쪽이 None이면 외장하드가 아닌 것이다.
fn read_volume(mount: &Path) -> Option<Option<Volume>> {
    let out = Command::new("/usr/sbin/diskutil").args(["info", "-plist"]).arg(mount).output().ok()?;
    let info = plist::Value::from_reader(Cursor::new(out.stdout)).ok()?.into_dictionary()?;
    let text = |k: &str| info.get(k).and_then(|v| v.as_string()).filter(|s| !s.is_empty()).map(String::from);
    let internal = info.get("Internal").and_then(|v| v.as_boolean())?;
    if internal || text("BusProtocol").as_deref() == Some("Disk Image") {
        return Some(None);
    }
    let name = text("VolumeName").unwrap_or_else(|| mount.file_name().unwrap_or_default().to_string_lossy().into());
    let size = info.get("TotalSize").and_then(|v| v.as_unsigned_integer()).unwrap_or(0);
    // 예전 앱과 같은 규칙이어야 옮겨 온 기록과 이어진다.
    let uuid = text("VolumeUUID").or_else(|| text("DiskUUID")).unwrap_or_else(|| format!("{name}:{size}"));
    let (product, kind) = text("DeviceIdentifier").and_then(|d| read_product(&d)).unwrap_or_default();
    let mut about = json!({});
    for (k, v) in [("product", product), ("kind", kind.into()), ("bus", text("BusProtocol").unwrap_or_default()),
        ("format", text("FilesystemUserVisibleName").or_else(|| text("FilesystemName")).unwrap_or_default())] {
        if !v.is_empty() {
            about[k] = json!(v);
        }
    }
    let hours = text("DeviceIdentifier").and_then(|d| CString::new(d).ok()).map_or(0, |d| unsafe { cd_hours(d.as_ptr()) });
    if hours > 0 {
        about["hours"] = json!(hours);
    }
    Some(Some(Volume { uuid, name: clean(&name), mount: mount.into(), info: about, usage: None }))
}

/// 연결된 외장하드. cache에는 이미 알아본 볼륨을 담아 같은 것을 다시 묻지 않는다.
pub fn volumes(cache: &mut HashMap<(PathBuf, u64), Option<Volume>>) -> Vec<Volume> {
    let root = device(Path::new("/Volumes"));
    let mut seen = HashMap::new();
    for e in std::fs::read_dir("/Volumes").into_iter().flatten().flatten() {
        let mount = e.path();
        let Some(dev) = device(&mount).filter(|d| Some(*d) != root) else { continue };
        if e.file_type().map_or(true, |t| t.is_symlink()) {
            continue;
        }
        let key = (mount.clone(), dev);
        // 막 연결했을 때처럼 알아보지 못한 것은 담아 두지 않고 다음에 다시 묻는다.
        if let Some(v) = cache.remove(&key).or_else(|| read_volume(&mount)) {
            seen.insert(key, v);
        }
    }
    *cache = seen;
    let mut v: Vec<_> = cache.values().flatten().cloned().collect();
    for x in &mut v {
        x.usage = usage(&x.mount).ok();
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// (전체, 사용한 용량)
pub fn usage(mount: &Path) -> Res<(i64, i64)> {
    let path = CString::new(mount.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let mut s = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // 안전: path는 0으로 끝나는 문자열이고, 성공했을 때만 채워진 값을 읽는다.
    if unsafe { libc::statfs(path.as_ptr(), s.as_mut_ptr()) } != 0 {
        return Err(tl!("외장하드의 용량을 읽지 못했어요.", "Couldn’t read the drive’s capacity."));
    }
    let s = unsafe { s.assume_init() };
    let block = s.f_bsize as i64;
    // 전체에서 남은 용량을 뺀다. 파인더가 보여 주는 값과 같다.
    Ok((s.f_blocks as i64 * block, (s.f_blocks as i64 - s.f_bavail as i64) * block))
}

/// -R은 위치만 보여 주고 파일을 열지 않는다.
pub fn reveal(path: &Path) -> Res<()> {
    match Command::new("/usr/bin/open").arg("-R").arg(path).status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(tl!("파인더를 열지 못했어요.", "Couldn’t open Finder.")),
    }
}

/// 외장하드 폴더를 파인더에서 연다.
pub fn open_folder(path: &Path) -> Res<()> {
    match Command::new("/usr/bin/open").arg(path).status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(tl!("파인더를 열지 못했어요.", "Couldn’t open Finder.")),
    }
}

/// 외장하드를 안전하게 추출한다. 강제 옵션은 쓰지 않으며, 다른 앱이 사용 중이면 실패를 돌려준다.
pub fn eject(mount: &Path) -> Res<()> {
    let out = Command::new("/usr/sbin/diskutil").arg("eject").arg(mount).output()
        .map_err(|_| tl!("외장하드를 추출하지 못했어요.", "Couldn’t eject the drive."))?;
    if out.status.success() {
        return Ok(());
    }
    let msg = format!("{} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).to_lowercase();
    if msg.contains("in use") || msg.contains("busy") || msg.contains("dissented") || msg.contains("unmount") {
        return Err(tl!("다른 앱에서 사용 중이라 추출할 수 없어요. 열려 있는 파일이나 창을 닫고 다시 시도해 주세요.", "Couldn’t eject because another app is using this drive. Close any open files or windows and try again."));
    }
    Err(tl!("외장하드를 추출하지 못했어요. 잠시 후 다시 시도해 주세요.", "Couldn’t eject the drive. Please try again in a moment."))
}
