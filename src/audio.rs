use std::sync::atomic::{AtomicU32, Ordering};

pub const WM_APP_VOLUME: u32 = 0x8002;

static VOL_PACKED: AtomicU32 = AtomicU32::new(50);

pub fn get_volume() -> (u32, bool) {
    let v = VOL_PACKED.load(Ordering::Relaxed);
    (v & 0xFF, (v & 0x100) != 0)
}

#[cfg(windows)]
mod imp {
use super::*;
use std::sync::mpsc;
use windows::core::{implement, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, EDataFlow, ERole,
    IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE, REG_QWORD,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    hwnd_raw: usize,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    fn OnNotify(&self, pnotify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if let Some(data) = unsafe { pnotify.as_ref() } {
            let pct = (data.fMasterVolume.clamp(0.0, 1.0) * 100.0).round() as u32;
            let muted = if data.bMuted.as_bool() { 0x100 } else { 0 };
            VOL_PACKED.store(pct | muted, Ordering::Relaxed);
            unsafe {
                let _ = PostMessageW(HWND(self.hwnd_raw as *mut _), WM_APP_VOLUME, None, None);
            }
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceNotifyClient {
    tx: mpsc::Sender<()>,
}

impl IMMNotificationClient_Impl for DeviceNotifyClient_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eConsole {
            let _ = self.tx.send(());
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

pub fn start(hwnd_raw: usize) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };

        let (tx, rx) = mpsc::channel::<()>();
        let client: IMMNotificationClient = DeviceNotifyClient { tx }.into();
        let _ = enumerator.RegisterEndpointNotificationCallback(&client);

        let cb: IAudioEndpointVolumeCallback = VolumeCallback { hwnd_raw }.into();
        let mut active_ep: Option<IAudioEndpointVolume> = None;

        let bind_default = |ep_slot: &mut Option<IAudioEndpointVolume>| {
            if let Some(old) = ep_slot.take() {
                let _ = old.UnregisterControlChangeNotify(&cb);
            }
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(ep_vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Ok(level) = ep_vol.GetMasterVolumeLevelScalar() {
                        let muted = ep_vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let pct = (level.clamp(0.0, 1.0) * 100.0).round() as u32;
                        VOL_PACKED.store(pct | if muted { 0x100 } else { 0 }, Ordering::Relaxed);
                    }
                    if ep_vol.RegisterControlChangeNotify(&cb).is_ok() {
                        *ep_slot = Some(ep_vol);
                    }
                }
            }
        };

        bind_default(&mut active_ep);
        // Sleep until default audio endpoint changes (e.g. Bluetooth headset connected)
        while rx.recv().is_ok() {
            while rx.try_recv().is_ok() {}
            bind_default(&mut active_ep);
        }
    });
}

/// Adjusts master output volume by `delta_pct` (e.g. +4 or -4).
pub fn step_volume(delta_pct: i32) {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(ep) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Ok(cur) = ep.GetMasterVolumeLevelScalar() {
                        let next = (cur + (delta_pct as f32 / 100.0)).clamp(0.0, 1.0);
                        let _ = ep.SetMasterVolumeLevelScalar(next, std::ptr::null());
                        if delta_pct > 0 {
                            if let Ok(muted) = ep.GetMute() {
                                if muted.as_bool() {
                                    let _ = ep.SetMute(false, std::ptr::null());
                                }
                            }
                        }
                    }
                }
            }
        }
        if hr.is_ok() {
            CoUninitialize();
        }
    }
}

/// Returns the current mute state of the default microphone.
pub fn get_mic_muted() -> bool {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            let ep = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            Some(ep.GetMute().ok()?.as_bool())
        })();
        if hr.is_ok() {
            CoUninitialize();
        }
        res.unwrap_or(false)
    }
}

/// Toggles default microphone mute state and returns the new `is_muted` state.
pub fn toggle_mic_mute() -> Option<bool> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
            let ep = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            let muted = ep.GetMute().ok()?.as_bool();
            let next = !muted;
            ep.SetMute(next, std::ptr::null()).ok()?;
            Some(next)
        })();
        if hr.is_ok() {
            CoUninitialize();
        }
        res
    }
}

/// Returns `(mic_in_use, cam_in_use)` by inspecting Windows CapabilityAccessManager consent keys.
pub fn get_privacy_state() -> (bool, bool) {
    let mic = is_capability_active(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone",
    );
    let cam = is_capability_active(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam",
    );
    (mic, cam)
}

fn is_capability_active(base_subkey: &str) -> bool {
    if check_consent_subkeys(base_subkey) {
        return true;
    }
    let non_pkg = format!("{}\\NonPackaged", base_subkey);
    check_consent_subkeys(&non_pkg)
}

fn check_consent_subkeys(subkey: &str) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        let wsub: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wsub.as_ptr()),
            0,
            KEY_ENUMERATE_SUB_KEYS | KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut idx = 0u32;
        let mut active = false;
        let wval: Vec<u16> = "LastUsedTimeStop\0".encode_utf16().collect();
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            if RegEnumKeyExW(
                hkey,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            idx += 1;
            let mut sub_hkey = HKEY::default();
            if RegOpenKeyExW(
                hkey,
                PCWSTR(name_buf.as_ptr()),
                0,
                KEY_QUERY_VALUE,
                &mut sub_hkey,
            )
            .is_ok()
            {
                let mut ty = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
                let mut stop_val = 1u64;
                let mut sz = std::mem::size_of::<u64>() as u32;
                let ok = RegQueryValueExW(
                    sub_hkey,
                    PCWSTR(wval.as_ptr()),
                    None,
                    Some(&mut ty),
                    Some(&mut stop_val as *mut u64 as *mut u8),
                    Some(&mut sz),
                )
                .is_ok();
                let _ = RegCloseKey(sub_hkey);
                if ok && ty == REG_QWORD && stop_val == 0 {
                    active = true;
                    break;
                }
            }
        }
        let _ = RegCloseKey(hkey);
        active
    }
}

/// Cycles to the next active audio output device and returns its friendly name.
pub fn cycle_audio_output() -> Option<String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let res = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let cur_dev = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let cur_id_pw = cur_dev.GetId().ok()?;
            let cur_id = cur_id_pw.to_string().ok()?;
            CoTaskMemFree(Some(cur_id_pw.0 as *const _));

            let col = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .ok()?;
            let count = col.GetCount().ok()?;
            if count < 2 {
                return None;
            }

            let mut ids = Vec::with_capacity(count as usize);
            let mut names = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(dev) = col.Item(i) {
                    if let Ok(id_pw) = dev.GetId() {
                        if let Ok(id_s) = id_pw.to_string() {
                            let name = device_friendly_name(&dev).unwrap_or_else(|| format!("Output {}", i + 1));
                            ids.push(id_s);
                            names.push(name);
                        }
                        CoTaskMemFree(Some(id_pw.0 as *const _));
                    }
                }
            }
            if ids.len() < 2 {
                return None;
            }
            let cur_idx = ids.iter().position(|id| id == &cur_id).unwrap_or(0);
            let next_idx = (cur_idx + 1) % ids.len();
            if set_default_audio_endpoint(&ids[next_idx]) {
                Some(names[next_idx].clone())
            } else {
                None
            }
        })();
        if hr.is_ok() {
            CoUninitialize();
        }
        res
    }
}

unsafe fn device_friendly_name(dev: &windows::Win32::Media::Audio::IMMDevice) -> Option<String> {
    const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    let store = dev.OpenPropertyStore(STGM_READ).ok()?;
    let prop = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok()?;
    let s = prop.to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

unsafe fn set_default_audio_endpoint(device_id: &str) -> bool {
    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    #[repr(C)]
    struct PolicyConfigVtbl {
        base: [usize; 13],
        set_default_endpoint: unsafe extern "system" fn(
            this: *mut std::ffi::c_void,
            wsz_device_id: PCWSTR,
            role: ERole,
        ) -> HRESULT,
    }

    let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
    if windows::Win32::System::Com::CoCreateInstance::<_, windows::core::IUnknown>(
        &CLSID_POLICY_CONFIG,
        None,
        CLSCTX_ALL,
    )
    .and_then(|unk| {
        let hr = (windows::core::Interface::vtable(&unk).QueryInterface)(
            windows::core::Interface::as_raw(&unk),
            &IID_IPOLICY_CONFIG,
            &mut raw,
        );
        hr.ok()
    })
    .is_err()
        || raw.is_null()
    {
        return false;
    }

    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
    let vtbl = &*(*(raw as *const *const PolicyConfigVtbl));
    let ok = (vtbl.set_default_endpoint)(raw, PCWSTR(wide.as_ptr()), eConsole).is_ok()
        && (vtbl.set_default_endpoint)(raw, PCWSTR(wide.as_ptr()), eMultimedia).is_ok()
        && (vtbl.set_default_endpoint)(raw, PCWSTR(wide.as_ptr()), eCommunications).is_ok();

    let unk_vtbl = &*(*(raw as *const *const windows::core::IUnknown_Vtbl));
    (unk_vtbl.Release)(raw);
    ok
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
mod imp {
    use super::*;
    use std::process::Command;

    pub fn start(_hwnd_raw: usize) {}

    pub fn step_volume(delta_pct: i32) {
        let cur = (VOL_PACKED.load(Ordering::Relaxed) & 0xFF) as i32;
        let next = (cur + delta_pct).clamp(0, 100) as u32;
        VOL_PACKED.store(next, Ordering::Relaxed);
        let arg = if delta_pct >= 0 {
            format!("+{}%", delta_pct)
        } else {
            format!("{}%", delta_pct)
        };
        let _ = Command::new("pactl")
            .args(["set-sink-volume", "@DEFAULT_SINK@", &arg])
            .status();
    }

    pub fn get_mic_muted() -> bool {
        false
    }

    pub fn toggle_mic_mute() -> Option<bool> {
        let _ = Command::new("pactl")
            .args(["set-source-mute", "@DEFAULT_SOURCE@", "toggle"])
            .status();
        Some(false)
    }

    pub fn get_privacy_state() -> (bool, bool) {
        (false, false)
    }

    pub fn cycle_audio_output() -> Option<String> {
        None
    }
}

#[cfg(unix)]
pub use imp::*;
