// 디스크가 스스로 세어 둔 '켜져 있던 시간'을 읽는다. 읽기 명령 하나만 보내고 설정이나 검사 명령은 보내지 않는다.
#include <CoreFoundation/CoreFoundation.h>
#include <IOKit/IOBSD.h>
#include <IOKit/IOCFPlugIn.h>
#include <IOKit/IOKitLib.h>
#include <IOKit/storage/ata/ATASMARTLib.h>
#include <IOKit/storage/nvme/NVMeSMARTLibExternal.h>
#include <stdbool.h>

static bool yes(io_service_t s, CFStringRef key) {
    CFTypeRef v = IORegistryEntryCreateCFProperty(s, key, kCFAllocatorDefault, 0);
    bool r = v && CFGetTypeID(v) == CFBooleanGetTypeID() && CFBooleanGetValue(v);
    if (v) CFRelease(v);
    return r;
}

static int64_t ata(IOCFPlugInInterface **p) {
    IOATASMARTInterface **i = NULL;
    ATASMARTData d = {0};
    int64_t hours = 0;
    if ((*p)->QueryInterface(p, CFUUIDGetUUIDBytes(kIOATASMARTInterfaceID), (void *)&i) || !i) return 0;
    if ((*i)->SMARTReadData(i, &d) == kIOReturnSuccess) {
        // 앞 2바이트 뒤에 12바이트짜리 항목이 30개 있고, 9번이 켜져 있던 시간이다.
        // 위쪽 바이트에 다른 값을 함께 담는 제품이 있어 아래 4바이트만 쓴다.
        const uint8_t *b = (const uint8_t *)&d + 2;
        for (int n = 0; n < 30; n++, b += 12)
            if (b[0] == 9) hours = b[5] | b[6] << 8 | b[7] << 16 | (int64_t)b[8] << 24;
    }
    (*i)->Release(i);
    return hours;
}

static int64_t nvme(IOCFPlugInInterface **p) {
    IONVMeSMARTInterface **i = NULL;
    NVMeSMARTData d = {0};
    int64_t hours = 0;
    if ((*p)->QueryInterface(p, CFUUIDGetUUIDBytes(kIONVMeSMARTInterfaceID), (void *)&i) || !i) return 0;
    if ((*i)->SMARTReadData(i, &d) == kIOReturnSuccess) hours = (int64_t)d.POWER_ON_HOURS[0];
    (*i)->Release(i);
    return hours;
}

/// 켜져 있던 시간. 알 수 없으면 0
int64_t cd_hours(const char *bsd) {
    io_registry_entry_t s = IOServiceGetMatchingService(0, IOBSDNameMatching(0, 0, bsd));
    int64_t hours = 0;
    while (s) {
        bool a = yes(s, CFSTR("SMART Capable")), n = !a && yes(s, CFSTR("NVMe SMART Capable"));
        if (a || n) {
            IOCFPlugInInterface **p = NULL;
            SInt32 score;
            if (!IOCreatePlugInInterfaceForService(s, a ? kIOATASMARTUserClientTypeID : kIONVMeSMARTUserClientTypeID, kIOCFPlugInInterfaceID, &p, &score) && p) {
                hours = a ? ata(p) : nvme(p);
                IODestroyPlugInInterface(p);
            }
            IOObjectRelease(s);
            break;
        }
        io_registry_entry_t up = 0;
        IORegistryEntryGetParentEntry(s, kIOServicePlane, &up);
        IOObjectRelease(s);
        s = up;
    }
    return hours > 0 && hours < 1000000 ? hours : 0;
}
