//! Layouts transcribed from SKSE 2.0.20 PluginAPI.h and GameThreads.h.
//! Only Skyrim SE 1.5.97 / Win64 is supported by this bootstrap.
use std::ffi::{c_char, c_void};

pub const RUNTIME: u32 = 0x0105_0610;
pub const SKSE_VERSION: u32 = 0x0200_0140;

#[repr(C)]
pub struct PluginInfo {
    pub info_version: u32,
    pub name: *const c_char,
    pub version: u32,
}
#[repr(C)]
pub struct SkseInterface {
    pub skse_version: u32,
    pub runtime_version: u32,
    pub editor_version: u32,
    pub is_editor: u32,
    pub query_interface: unsafe extern "C" fn(u32) -> *mut c_void,
    pub get_plugin_handle: unsafe extern "C" fn() -> u32,
    pub get_release_index: unsafe extern "C" fn() -> u32,
    pub get_plugin_info: unsafe extern "C" fn(*const c_char) -> *const PluginInfo,
}
#[repr(C)]
pub struct Message {
    pub sender: *const c_char,
    pub kind: u32,
    pub data_len: u32,
    pub data: *mut c_void,
}
pub type MessageCallback = unsafe extern "C" fn(*mut Message);
#[repr(C)]
pub struct Messaging {
    pub version: u32,
    pub register_listener: unsafe extern "C" fn(u32, *const c_char, MessageCallback) -> bool,
    pub dispatch: unsafe extern "C" fn(u32, u32, *mut c_void, u32, *const c_char) -> bool,
    pub get_event_dispatcher: unsafe extern "C" fn(u32) -> *mut c_void,
}
pub type SerializationCallback = unsafe extern "C" fn(*mut Serialization);
#[repr(C)]
pub struct Serialization {
    pub version: u32,
    pub set_unique_id: unsafe extern "C" fn(u32, u32),
    pub set_revert_callback: unsafe extern "C" fn(u32, SerializationCallback),
    pub set_save_callback: unsafe extern "C" fn(u32, SerializationCallback),
    pub set_load_callback: unsafe extern "C" fn(u32, SerializationCallback),
    pub set_form_delete_callback: unsafe extern "C" fn(u32, unsafe extern "C" fn(u64)),
    pub write_record: unsafe extern "C" fn(u32, u32, *const c_void, u32) -> bool,
    pub open_record: unsafe extern "C" fn(u32, u32) -> bool,
    pub write_record_data: unsafe extern "C" fn(*const c_void, u32) -> bool,
    pub get_next_record_info: unsafe extern "C" fn(*mut u32, *mut u32, *mut u32) -> bool,
    pub read_record_data: unsafe extern "C" fn(*mut c_void, u32) -> u32,
    pub resolve_handle: unsafe extern "C" fn(u64, *mut u64) -> bool,
    pub resolve_form_id: unsafe extern "C" fn(u32, *mut u32) -> bool,
}
#[repr(C)]
pub struct Tasks {
    pub version: u32,
    pub add_task: unsafe extern "C" fn(*mut Task),
    pub add_ui_task: unsafe extern "C" fn(*mut c_void),
}
// TaskDelegate has Run and Dispose, and NO virtual destructor in this SDK.
// Win64 C/thiscall use the same calling convention. Do not reuse this on Win32.
#[repr(C)]
pub struct TaskVtable {
    pub run: unsafe extern "C" fn(*mut Task),
    pub dispose: unsafe extern "C" fn(*mut Task),
}
#[repr(C)]
pub struct Task {
    pub vtable: *const TaskVtable,
    pub generation: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};
    #[test]
    fn win64_layouts_match_sdk() {
        assert_eq!(size_of::<usize>(), 8);
        assert_eq!(size_of::<PluginInfo>(), 24);
        assert_eq!(size_of::<SkseInterface>(), 48);
        assert_eq!(offset_of!(SkseInterface, query_interface), 16);
        assert_eq!(size_of::<Messaging>(), 32);
        assert_eq!(size_of::<Message>(), 24);
        assert_eq!(size_of::<Serialization>(), 104);
        assert_eq!(offset_of!(Serialization, write_record), 48);
        assert_eq!(size_of::<Tasks>(), 24);
        assert_eq!(size_of::<TaskVtable>(), 16);
    }
}
