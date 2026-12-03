"""Check machine, subsystem floor and runtime imports of shipped Windows binaries."""
import argparse
import pathlib
import struct

parser = argparse.ArgumentParser()
parser.add_argument("binary", type=pathlib.Path)
parser.add_argument("arch", choices=["x86", "x64", "arm64"])
parser.add_argument("--win7", action="store_true")
args = parser.parse_args()
data = args.binary.read_bytes()
word = lambda at: struct.unpack_from("<H", data, at)[0]
dword = lambda at: struct.unpack_from("<I", data, at)[0]
pe = dword(60)
assert data[pe:pe + 4] == b"PE\0\0"
assert word(pe + 4) == {"x86": 0x14c, "x64": 0x8664, "arm64": 0xaa64}[args.arch]
opt = pe + 24
wide = word(opt) == 0x20b
table = opt + word(pe + 20)
sections = [tuple(dword(s + off) for off in [12, 16, 20])
            for s in range(table, table + 40 * word(pe + 6), 40)]
def offset(rva):
    return next(raw + rva - va for va, size, raw in sections if va <= rva < va + size)
def string(at):
    return data[at:data.index(0, at)].decode("ascii")
imports = {}
record = offset(dword(opt + (112 if wide else 96) + 8))
while dword(record + 12):
    dll = string(offset(dword(record + 12))).lower()
    pos = offset(dword(record) or dword(record + 16))
    fmt = "<Q" if wide else "<I"
    step = struct.calcsize(fmt)
    funcs = set()
    while (entry := struct.unpack_from(fmt, data, pos)[0]):
        if not entry >> (8 * step - 1): funcs.add(string(offset(entry) + 2))
        pos += step
    imports[dll] = funcs
    record += 20
if args.win7:
    assert (word(opt + 48), word(opt + 50)) <= (6, 1), "PE requires a newer Windows subsystem"
    allowed = {"kernel32.dll","msvcrt.dll","advapi32.dll","user32.dll","gdi32.dll","winmm.dll",
               "bcrypt.dll","ntdll.dll","ws2_32.dll","userenv.dll","shell32.dll","ole32.dll",
               "oleaut32.dll","comctl32.dll","comdlg32.dll","crypt32.dll","winhttp.dll","psapi.dll","secur32.dll","iphlpapi.dll"}
    assert imports.keys() <= allowed, f"Unexpected runtime dependencies: {imports.keys() - allowed}"
    unavailable = {"BCryptHash","WaitOnAddress","WakeByAddressSingle","WakeByAddressAll","GetSystemTimePreciseAsFileTime",
                   "GetTempPath2W","GetFileInformationByHandleEx2","GetThreadDescription","SetThreadDescription","ProcessPrng"}
    assert not unavailable.intersection(set().union(*imports.values())), "Unexpected newer static API"
print(args.binary.name, args.arch, "imports:", ", ".join(sorted(imports)))
