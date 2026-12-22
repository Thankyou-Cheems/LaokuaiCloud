use std::{
    ffi::OsStr,
    mem::size_of,
    net::Ipv4Addr,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::{IpHelper::*, Ndis::*},
    Networking::WinSock::*,
    Security::Cryptography::*,
    System::{Console::*, DataExchange::*, Memory::*, Registry::*, Threading::*},
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
pub fn wide(v: impl AsRef<OsStr>) -> Vec<u16> {
    v.as_ref().encode_wide().chain([0]).collect()
}
pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Handle {
    pub fn exited(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) != WAIT_TIMEOUT }
    }
    pub fn open(pid: u32) -> Result<Self, ()> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x00100000, 0, pid);
            if h.is_null() {
                Err(())
            } else {
                Ok(Self(h))
            }
        }
    }
    pub fn path(&self) -> Result<PathBuf, ()> {
        unsafe {
            let mut b = vec![0; 32768];
            let mut n = b.len() as u32;
            if QueryFullProcessImageNameW(self.0, 0, b.as_mut_ptr(), &mut n) == 0 {
                return Err(());
            }
            Ok(PathBuf::from(
                String::from_utf16(&b[..n as usize]).map_err(|_| ())?,
            ))
        }
    }
}
pub fn squad() -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        Handle::open(pid).and_then(|h| h.path()).is_ok_and(|p| {
            matches!(
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .as_str(),
                "squadgame.exe" | "squadgame-win64-shipping.exe"
            )
        })
    }
}
pub fn pressed(code: u16, loose: bool) -> bool {
    let down = |k| unsafe { GetAsyncKeyState(k) < 0 };
    if code == 0 || !down((code & 255) as i32) {
        return false;
    }
    let mods = (down(17) as u16) * 256 + (down(18) as u16) * 512 + (down(16) as u16) * 1024;
    if loose {
        mods & code == code & !255
    } else {
        mods == code & !255
    }
}
pub fn random() -> Result<String, ()> {
    let mut bytes = [0u8; 32];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(());
    }
    Ok(bytes.iter().map(|x| format!("{x:02x}")).collect())
}
pub fn protect(input: &[u8], seal: bool) -> Result<Vec<u8>, ()> {
    let src = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut dst = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if seal {
            CryptProtectData(
                &src,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        } else {
            CryptUnprotectData(
                &src,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        };
        if ok == 0 || dst.pbData.is_null() {
            return Err(());
        }
        let data = std::slice::from_raw_parts(dst.pbData, dst.cbData as usize).to_owned();
        LocalFree(dst.pbData.cast());
        Ok(data)
    }
}
pub fn elevate(args: &str) -> Result<Handle, ()> {
    let exe = wide(std::env::current_exe().map_err(|_| ())?);
    let args = wide(args);
    let verb = wide("runas");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        return Err(());
    }
    Ok(Handle(info.hProcess))
}
pub fn interrupt(id: u32) -> bool {
    unsafe {
        if AttachConsole(id) == 0 {
            return false;
        }
        let mut ids = [0; 3];
        let good = GetConsoleProcessList(ids.as_mut_ptr(), 3) == 2
            && ids.contains(&std::process::id())
            && ids.contains(&id)
            && SetConsoleCtrlHandler(None, 1) != 0
            && GenerateConsoleCtrlEvent(0, 0) != 0;
        FreeConsole();
        good
    }
}
pub fn clean_rules(exe: &Path) {
    use windows::{
        core::BSTR,
        Win32::{NetworkManagement::WindowsFirewall::*, System::Com::*},
    };
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        if let Ok(policy) =
            CoCreateInstance::<_, INetFwPolicy2>(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
        {
            if let Ok(rules) = policy.Rules() {
                for direction in ["Inbound", "Outbound"] {
                    for protocol in ["TCP", "UDP", "ICMP", "ALL"] {
                        let _ = rules.Remove(&BSTR::from(format!(
                            "EasyTier Laokuai-Friends - {protocol} Protocol ({direction})"
                        )));
                    }
                    let _ = rules.Remove(&BSTR::from(format!(
                        "EasyTier {} ({direction})",
                        exe.display()
                    )));
                }
            }
        }
        CoUninitialize();
    }
}
pub fn adapter(ip: Ipv4Addr) -> bool {
    unsafe {
        let mut len = 16384;
        for _ in 0..3 {
            let mut buf = vec![0u64; len as usize / 8 + 1];
            let mut p = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            match GetAdaptersAddresses(AF_INET as u32, 0, null(), p, &mut len) {
                ERROR_BUFFER_OVERFLOW if len < 4000000 => continue,
                NO_ERROR => {}
                _ => return false,
            }
            let name = wide("Laokuai-Friends");
            while let Some(a) = p.as_ref() {
                if a.OperStatus == IfOperStatusUp
                    && !a.FriendlyName.is_null()
                    && name
                        .iter()
                        .enumerate()
                        .all(|(i, c)| *a.FriendlyName.add(i) == *c)
                {
                    let mut q = a.FirstUnicastAddress;
                    while let Some(u) = q.as_ref() {
                        if u.Address.iSockaddrLength >= size_of::<SOCKADDR_IN>() as i32
                            && !u.Address.lpSockaddr.is_null()
                        {
                            let s = &*u.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                            if s.sin_family == AF_INET
                                && s.sin_addr.S_un.S_addr.to_ne_bytes() == ip.octets()
                            {
                                return true;
                            }
                        }
                        q = u.Next;
                    }
                }
                p = a.Next;
            }
            break;
        }
        false
    }
}
pub fn copy(s: &str) -> bool {
    unsafe {
        let data = wide(s);
        let window = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        if window.is_null() {
            return false;
        }
        let mut ok = false;
        if OpenClipboard(window) != 0 {
            let h = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
            if !h.is_null() {
                let p = GlobalLock(h);
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
                    GlobalUnlock(h);
                    ok = EmptyClipboard() != 0 && !SetClipboardData(13, h).is_null();
                }
                if !ok {
                    GlobalFree(h);
                }
            }
            CloseClipboard();
        }
        DestroyWindow(window);
        ok
    }
}
pub fn choose() -> Option<PathBuf> {
    unsafe {
        let filter = wide("EasyTier 2.7.1\0*.zip\0");
        let mut path = vec![0u16; 32768];
        let mut f = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as u32,
            lpstrFilter: filter.as_ptr(),
            Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut f) == 0 {
            return None;
        }
        Some(PathBuf::from(
            String::from_utf16(&path[..path.iter().position(|&x| x == 0)?]).ok()?,
        ))
    }
}
pub fn download_prompt() -> i32 {
    unsafe {
        MessageBoxW(null_mut(),wide("需要 EasyTier 2.7.1。是否从 GitHub 下载并校验？选择“否”可导入官方 Windows x86_64 压缩包。").as_ptr(),wide("唠蒯 · 准备游戏网络").as_ptr(),MB_YESNOCANCEL|MB_SETFOREGROUND)
    }
}
pub fn scoped() -> bool {
    unsafe {
        let mut key = null_mut();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            wide(r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig").as_ptr(),
            0,
            KEY_READ,
            &mut key,
        ) != 0
        {
            return false;
        }
        let mut valid = false;
        for i in 0..1024 {
            let mut sub = [0; 256];
            let mut n = 256;
            if RegEnumKeyExW(
                key,
                i,
                sub.as_mut_ptr(),
                &mut n,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            ) != 0
            {
                break;
            }
            let read = |field: &str, kind: u32| {
                let mut b = [0u16; 2048];
                let mut len = 4096;
                if RegGetValueW(
                    key,
                    sub.as_ptr(),
                    wide(field).as_ptr(),
                    kind,
                    null_mut(),
                    b.as_mut_ptr().cast(),
                    &mut len,
                ) == 0
                {
                    String::from_utf16_lossy(&b[..len as usize / 2])
                } else {
                    String::new()
                }
            };
            if read("Comment", RRF_RT_REG_SZ).trim_end_matches('\0') == "EasyTier Magic DNS"
                && read("Name", RRF_RT_REG_MULTI_SZ)
                    .split('\0')
                    .any(|s| s.trim_matches('.').eq_ignore_ascii_case("lk.home.arpa"))
            {
                valid = true;
                break;
            }
        }
        RegCloseKey(key);
        valid
    }
}
#[test]
fn protected_roundtrip() {
    let key = random().unwrap();
    let out = protect(key.as_bytes(), true).unwrap();
    assert_ne!(out, key.as_bytes());
    assert_eq!(protect(&out, false).unwrap(), key.as_bytes());
}
