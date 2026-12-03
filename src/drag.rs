#[cfg(windows)]
mod imp {
use windows::core::{implement, HRESULT, PCWSTR};
use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILClone, ILFindLastID, ILFree, ILRemoveLastID, SHCreateDataObject, SHParseDisplayName,
};

#[implement(IDropSource)]
struct SimpleDropSource;

impl IDropSource_Impl for SimpleDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescapepressed: BOOL,
        grfkeystate: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if fescapepressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub fn start_file_drag(path: &str) {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut full_pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut full_pidl, 0, None).is_err()
            || full_pidl.is_null()
        {
            return;
        }
        let parent_pidl = ILClone(full_pidl);
        if !parent_pidl.is_null() {
            let _ = ILRemoveLastID(Some(parent_pidl));
            let child_pidl = ILFindLastID(full_pidl) as *const ITEMIDLIST;
            let apidl = [child_pidl];
            if let Ok(data_obj) =
                SHCreateDataObject::<_, IDataObject>(Some(parent_pidl), Some(&apidl), None)
            {
                let src: IDropSource = SimpleDropSource.into();
                let mut effect = DROPEFFECT(0);
                let _ = DoDragDrop(
                    &data_obj,
                    &src,
                    DROPEFFECT_COPY | DROPEFFECT_MOVE,
                    &mut effect,
                );
            }
            ILFree(Some(parent_pidl));
        }
        ILFree(Some(full_pidl));
    }
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
pub fn start_file_drag(path: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(not(target_os = "macos"))]
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
    }
}
