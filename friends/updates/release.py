import argparse
import base64
import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import json
import os
from pathlib import Path
import sys
import zipfile
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path(__file__).resolve().parents[2]
PUB = ROOT / "friends/desktop/src/update-public.txt"
MAX = 25 * 1024 * 1024
CHANNEL = "laokuai-friends-win-x64"
PREFIX = b"Laokuai/Friends/windows-x64/v1\n"


class Blob(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("data", ct.c_void_p)]


def dpapi(data, decrypt=False):
    library = ct.WinDLL("crypt32", use_last_error=True)
    transform = library.CryptUnprotectData if decrypt else library.CryptProtectData
    transform.argtypes = [ct.POINTER(Blob), ct.c_void_p, ct.c_void_p, ct.c_void_p, ct.c_void_p, wt.DWORD, ct.POINTER(Blob)]
    transform.restype = wt.BOOL
    src = ct.create_string_buffer(data)
    src_blob, dst = Blob(len(data), ct.addressof(src)), Blob()
    if not transform(ct.byref(src_blob), None, None, None, None, 1, ct.byref(dst)):
        raise ct.WinError(ct.get_last_error())
    try:
        return ct.string_at(dst.data, dst.size)
    finally:
        ct.memset(dst.data, 0, dst.size)
        ct.windll.kernel32.LocalFree(ct.c_void_p(dst.data))


def b64(data):
    return base64.b64encode(data).decode("ascii")


def keypair(init):
    path = Path(os.environ["LOCALAPPDATA"]) / "LaokuaiPublisher" / "friends-v1.dpapi"
    if init and not path.exists():
        if PUB.exists():
            raise RuntimeError("Public key already pinned. Recover the existing publisher profile.")
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as f:
            f.write(dpapi(Ed25519PrivateKey.generate().private_bytes_raw()))
    key = Ed25519PrivateKey.from_private_bytes(dpapi(path.read_bytes(), True))
    public = b64(key.public_key().public_bytes_raw())
    if init and not PUB.exists():
        PUB.write_text(public + "\n", encoding="ascii")
    if PUB.read_text(encoding="ascii").strip() != public:
        raise RuntimeError("Publisher identity mismatch")
    return key


def digest(data):
    return hashlib.sha256(data).hexdigest()


def from_zip(path):
    if digest(path.read_bytes()) != Path(str(path)+".sha256").read_text().split()[0].lower():
        raise ValueError("Package mismatch")
    with zipfile.ZipFile(path) as archive:
        return archive.read("Laokuai.exe")


def save(path, raw):
    if not 0 < len(raw) <= MAX:
        raise ValueError("Static asset outside free size limit")
    path.write_bytes(raw)
    return {"sha256": digest(raw), "size": len(raw)}


def package(key, version, previous, root):
    import zstandard as zstd
    output = root / "laokuai"
    if root.exists() and list(root.iterdir()):
        raise ValueError("Use a new empty output directory")
    output.mkdir(parents=True)
    path = ROOT / f".local/Laokuai-Friends-{version:02}-win-x64.zip"
    exe = from_zip(path)
    if exe != (ROOT / f".local/friends{version:02}/Laokuai.exe").read_bytes():
        raise ValueError("ZIP and staged executable differ")
    save(output / path.name, path.read_bytes())
    save(output / (path.name+".sha256"), Path(str(path)+".sha256").read_bytes())
    full = zstd.ZstdCompressor(level=12).compress(exe)
    entry = {"channel": CHANNEL, "version": version, "sha256": digest(exe), "size": len(exe),
             "full": save(output / f"v{version}-full.bin", full), "deltas": []}
    if zstd.ZstdDecompressor().decompress(full) != exe:
        raise ValueError("Full mismatch")
    for prev in previous:
        if not 0 < prev < version:
            raise ValueError("Not a previous version")
        base = from_zip(ROOT / f".local/Laokuai-Friends-{prev:02}-win-x64.zip")
        dictionary = zstd.ZstdCompressionDict(base, dict_type=zstd.DICT_TYPE_RAWCONTENT)
        opts = zstd.ZstdCompressionParameters.from_level(13, window_log=27, enable_ldm=True)
        patch = zstd.ZstdCompressor(compression_params=opts, dict_data=dictionary).compress(exe)
        if zstd.ZstdDecompressor(dict_data=dictionary).decompress(patch) != exe:
            raise ValueError("Delta mismatch")
        if len(patch) < len(full):
            entry["deltas"].append({"from": prev, "base": digest(base),
                "blob": save(output / f"v{version}-from-{prev}.bin", patch)})
    payload = json.dumps(entry, separators=(",", ":"), sort_keys=True).encode()
    signature = key.sign(PREFIX + payload)
    key.public_key().verify(signature, PREFIX + payload)
    save(output / "channel.json", json.dumps({"payload":b64(payload), "signature":b64(signature)}, separators=(",", ":")).encode())
    headers = Path(__file__).with_name("headers.txt").read_text(encoding="ascii").rstrip()+"\n"
    for asset in sorted(output.iterdir()):
        if asset.suffix not in (".bin", ".zip", ".sha256"):
            continue
        content_type = {".bin":"application/octet-stream", ".zip":"application/zip", ".sha256":"text/plain"}[asset.suffix]
        headers += f"/laokuai/{asset.name}\n  Cache-Control: public, max-age=31536000, immutable\n  Content-Type: {content_type}\n"
    (root / "_headers").write_text(headers, encoding="ascii")
    print(json.dumps({"version":version,"full":len(full),"patches":{p["from"]:p["blob"]["size"] for p in entry["deltas"]}}))


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--init", action="store_true")
    cli.add_argument("--version", type=int)
    cli.add_argument("--previous", nargs="*", type=int, default=[])
    cli.add_argument("--output", type=Path)
    args = cli.parse_args()
    publisher = keypair(args.init)
    if args.init:
        print("Windows user DPAPI key and public identity verified")
    elif args.version and args.output:
        package(publisher, args.version, args.previous, args.output)
    else:
        sys.exit("version and output required")
