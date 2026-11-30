use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use windows::core::{implement, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eConsole, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_APP_VOLUME: u32 = 0x8002;

static VOL_PACKED: AtomicU32 = AtomicU32::new(50);

pub fn get_volume() -> (u32, bool) {
    let v = VOL_PACKED.load(Ordering::Relaxed);
    (v & 0xFF, (v & 0x100) != 0)
}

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
