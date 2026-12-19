import AVFoundation
import Foundation
import ImageIO
@preconcurrency import QuickLookThumbnailing
import UniformTypeIdentifiers

/// 다른 스레드에서 채우고 기다리는 쪽에서 읽는 값.
private final class Box<T>: @unchecked Sendable {
    private let lock = NSLock()
    private var value: T?
    func set(_ v: T?) { lock.lock(); value = v; lock.unlock() }
    func get() -> T? { lock.lock(); defer { lock.unlock() }; return value }
}

/// 투명한 그림은 흰 바탕에 올려 JPEG로 바꾼다.
private func jpeg(_ image: CGImage) -> Data? {
    var img = image
    if ![.none, .noneSkipLast, .noneSkipFirst].contains(image.alphaInfo),
       let c = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0,
                         space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) {
        let r = CGRect(x: 0, y: 0, width: image.width, height: image.height)
        c.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
        c.fill(r)
        c.draw(image, in: r)
        img = c.makeImage() ?? image
    }
    let d = NSMutableData()
    guard let dst = CGImageDestinationCreateWithData(d, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(dst, img, [kCGImageDestinationLossyCompressionQuality: 0.6] as CFDictionary)
    return CGImageDestinationFinalize(dst) ? d as Data : nil
}

private func shrink(_ src: CGImageSource, _ px: Int) -> Data? {
    let o: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                              kCGImageSourceCreateThumbnailWithTransform: true,
                              kCGImageSourceThumbnailMaxPixelSize: px]
    return CGImageSourceCreateThumbnailAtIndex(src, 0, o as CFDictionary).flatMap(jpeg)
}

private func quickLook(_ url: URL, _ px: Int, _ timeout: Double) -> Data? {
    let r = QLThumbnailGenerator.Request(fileAt: url, size: CGSize(width: px, height: px), scale: 1, representationTypes: .thumbnail)
    let done = DispatchSemaphore(value: 0), box = Box<Data>()
    QLThumbnailGenerator.shared.generateBestRepresentation(for: r) { t, _ in
        box.set(t.flatMap { jpeg($0.cgImage) })
        done.signal()
    }
    if done.wait(timeout: .now() + timeout) == .timedOut { QLThumbnailGenerator.shared.cancel(r) }
    return box.get()
}

private func give(_ d: Data?, _ len: UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>? {
    guard let d, !d.isEmpty else { return nil }
    let p = UnsafeMutablePointer<UInt8>.allocate(capacity: d.count)
    d.copyBytes(to: p, count: d.count)
    len.pointee = d.count
    return p
}

/// 파일의 작은 그림. kind는 1 사진, 2 영상, 3 문서. 사진은 해상도, 영상은 길이(초)도 채운다.
@_cdecl("cd_preview")
public func cdPreview(_ path: UnsafePointer<CChar>, _ kind: Int32, _ px: Int, _ timeout: Double, _ len: UnsafeMutablePointer<Int>,
                      _ w: UnsafeMutablePointer<Int>, _ h: UnsafeMutablePointer<Int>,
                      _ seconds: UnsafeMutablePointer<Double>) -> UnsafeMutablePointer<UInt8>? {
    autoreleasepool {
        let url = URL(fileURLWithPath: String(cString: path))
        var out = quickLook(url, px, timeout)
        if kind == 1, let src = CGImageSourceCreateWithURL(url as CFURL, nil) {
            // 확장자가 실제 형식과 다르면 훑어보기가 실패하므로 내용으로 다시 읽는다.
            if out == nil { out = shrink(src, px) }
            if let p = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any] {
                w.pointee = p[kCGImagePropertyPixelWidth] as? Int ?? 0
                h.pointee = p[kCGImagePropertyPixelHeight] as? Int ?? 0
                if (p[kCGImagePropertyOrientation] as? Int ?? 1) >= 5 { swap(&w.pointee, &h.pointee) }
            }
        }
        if kind == 2, out != nil {
            let done = DispatchSemaphore(value: 0), box = Box<Double>()
            Task.detached {
                box.set(try? await AVURLAsset(url: url).load(.duration).seconds)
                done.signal()
            }
            _ = done.wait(timeout: .now() + 5)
            if let s = box.get(), s.isFinite { seconds.pointee = s }
        }
        return give(out, len)
    }
}

/// 회사 이름이 모델에 이미 들어 있으면 한 번만 적는다.
private func camera(_ make: String?, _ model: String?) -> String? {
    let a = (make ?? "").trimmingCharacters(in: .whitespacesAndNewlines), b = (model ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    guard !b.isEmpty else { return a.isEmpty ? nil : a }
    let first = a.split(separator: " ").first.map(String.init) ?? ""
    return first.isEmpty || b.lowercased().hasPrefix(first.lowercased()) ? b : first + " " + b
}

private func photoFacts(_ url: URL) -> [String: Any] {
    guard let src = CGImageSourceCreateWithURL(url as CFURL, nil), let p = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any] else { return [:] }
    let exif = p[kCGImagePropertyExifDictionary] as? [CFString: Any] ?? [:], tiff = p[kCGImagePropertyTIFFDictionary] as? [CFString: Any] ?? [:]
    var o: [String: Any] = [:]
    // '2024:05:01 12:33:10'으로 적혀 있다. 비어 있거나 0으로만 채운 파일도 있다.
    if let t = exif[kCGImagePropertyExifDateTimeOriginal] as? String, t.count >= 16, let y = Int(t.prefix(4)), y > 1900 {
        o["at"] = t.prefix(10).replacingOccurrences(of: ":", with: "-") + t.dropFirst(10).prefix(6)
    }
    o["cam"] = camera(tiff[kCGImagePropertyTIFFMake] as? String, tiff[kCGImagePropertyTIFFModel] as? String)
    if let l = (exif[kCGImagePropertyExifLensModel] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !l.isEmpty { o["lens"] = l }
    o["iso"] = (exif[kCGImagePropertyExifISOSpeedRatings] as? [NSNumber])?.first
    for (k, n) in [(kCGImagePropertyExifFNumber, "f"), (kCGImagePropertyExifExposureTime, "t"), (kCGImagePropertyExifFocalLength, "mm")] {
        if let v = exif[k] as? Double, v.isFinite, v > 0 { o[n] = v }
    }
    var (w, h) = (p[kCGImagePropertyPixelWidth] as? Int ?? 0, p[kCGImagePropertyPixelHeight] as? Int ?? 0)
    if (p[kCGImagePropertyOrientation] as? Int ?? 1) >= 5 { swap(&w, &h) }
    if w > 0, h > 0 { o["w"] = w; o["h"] = h }
    return o
}

private let codecs = ["avc1": "H.264", "avc3": "H.264", "hvc1": "HEVC", "hev1": "HEVC", "apco": "ProRes 422 Proxy", "apcs": "ProRes 422 LT", "apcn": "ProRes 422",
                      "apch": "ProRes 422 HQ", "ap4h": "ProRes 4444", "ap4x": "ProRes 4444 XQ", "aprn": "ProRes RAW", "aprh": "ProRes RAW HQ", "av01": "AV1",
                      "mp4v": "MPEG-4", "rle ": "Animation", "jpeg": "Photo JPEG", "png ": "PNG", "AVdn": "DNxHD", "AVdh": "DNxHR"]

private func videoFacts(_ url: URL) async -> Data? {
    let a = AVURLAsset(url: url)
    var o: [String: Any] = [:]
    if let item = try? await a.load(.creationDate), let d = try? await item.load(.dateValue) {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH:mm"
        // 날짜를 모르는 프로그램은 1904년이나 1970년으로 적는다.
        if d.timeIntervalSince1970 > 631_152_000 { o["at"] = f.string(from: d) }
    }
    if let meta = try? await a.load(.commonMetadata) {
        func text(_ id: AVMetadataIdentifier) async -> String? {
            guard let i = AVMetadataItem.metadataItems(from: meta, filteredByIdentifier: id).first else { return nil }
            return try? await i.load(.stringValue)
        }
        o["cam"] = camera(await text(.commonIdentifierMake), await text(.commonIdentifierModel))
    }
    if let t = try? await a.loadTracks(withMediaType: .video).first,
       let (size, turn, fps, formats) = try? await t.load(.naturalSize, .preferredTransform, .nominalFrameRate, .formatDescriptions) {
        let r = CGRect(origin: .zero, size: size).applying(turn)
        if r.width >= 1, r.height >= 1 { o["w"] = Int(r.width.rounded()); o["h"] = Int(r.height.rounded()) }
        if fps.isFinite, fps > 0 { o["fps"] = (Double(fps) * 1000).rounded() / 1000 }
        if let f = formats.first {
            let c = CMFormatDescriptionGetMediaSubType(f)
            let s = String(bytes: [24, 16, 8, 0].map { UInt8(c >> $0 & 255) }, encoding: .ascii) ?? ""
            let name = codecs[s] ?? s.trimmingCharacters(in: .whitespaces)
            if !name.isEmpty { o["codec"] = name }
        }
    }
    return o.isEmpty ? nil : try? JSONSerialization.data(withJSONObject: o, options: .sortedKeys)
}

/// 사진과 영상에 적힌 촬영 정보(JSON). 찍은 위치는 읽지 않는다.
@_cdecl("cd_facts")
public func cdFacts(_ path: UnsafePointer<CChar>, _ kind: Int32, _ timeout: Double, _ len: UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>? {
    autoreleasepool {
        let url = URL(fileURLWithPath: String(cString: path))
        if kind == 1 {
            let o = photoFacts(url)
            return o.isEmpty ? nil : give(try? JSONSerialization.data(withJSONObject: o, options: .sortedKeys), len)
        }
        let done = DispatchSemaphore(value: 0), box = Box<Data>()
        let task = Task.detached {
            box.set(await videoFacts(url))
            done.signal()
        }
        if done.wait(timeout: .now() + timeout) == .timedOut { task.cancel() }
        return give(box.get(), len)
    }
}

/// 이미 읽은 그림 파일의 내용을 줄인다.
@_cdecl("cd_shrink")
public func cdShrink(_ bytes: UnsafePointer<UInt8>, _ count: Int, _ px: Int, _ len: UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>? {
    autoreleasepool {
        CGImageSourceCreateWithData(Data(bytes: bytes, count: count) as CFData, nil).flatMap { give(shrink($0, px), len) }
    }
}

@_cdecl("cd_free")
public func cdFree(_ p: UnsafeMutablePointer<UInt8>) { p.deallocate() }
