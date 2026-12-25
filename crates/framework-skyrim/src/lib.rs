//! Retired bootstrap kept only for its ABI layout regression tests.
#![cfg(test)]
#![allow(non_snake_case)]
mod abi;
use abi::*;
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

const RECORD: u32 = u32::from_le_bytes(*b"NTRF");
static GENERATION: AtomicU64 = AtomicU64::new(1);
static STATE: Mutex<SaveState> = Mutex::new(SaveState {
    schema: 1,
    main_thread_checks: 0,
});
#[derive(Default, Serialize, Deserialize)]
struct SaveState {
    schema: u32,
    main_thread_checks: u64,
}

fn log(message: &str) {
    use std::io::Write;
    // Relative to the running game's directory, never includes user data in network requests.
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("NTRFramework.log")
    {
        let _ = writeln!(file, "{message}");
    }
}
fn guard(action: impl FnOnce() -> bool) -> bool {
    catch_unwind(AssertUnwindSafe(action)).unwrap_or_else(|_| {
        log("callback panic contained");
        false
    })
}

/// # Safety
/// SKSE supplies a valid interface and writable PluginInfo for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn SKSEPlugin_Query(
    skse: *const SkseInterface,
    info: *mut PluginInfo,
) -> bool {
    guard(|| {
        if info.is_null() || skse.is_null() {
            return false;
        }
        unsafe {
            *info = PluginInfo {
                info_version: 1,
                name: c"NTRFramework".as_ptr(),
                version: 1,
            };
        }
        let skse = unsafe { &*skse };
        skse.is_editor == 0 && skse.runtime_version == RUNTIME && skse.skse_version == SKSE_VERSION
    })
}

/// # Safety
/// Called by SKSE with its live process-wide interface. Only the verified SDK layout is accepted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn SKSEPlugin_Load(skse: *const SkseInterface) -> bool {
    guard(|| {
        if skse.is_null() {
            return false;
        }
        let skse = unsafe { &*skse };
        if skse.is_editor != 0
            || skse.runtime_version != RUNTIME
            || skse.skse_version != SKSE_VERSION
        {
            return false;
        }
        unsafe {
            let messaging = (skse.query_interface)(5) as *const Messaging;
            let serialization = (skse.query_interface)(3) as *const Serialization;
            let tasks = (skse.query_interface)(4) as *const Tasks;
            if messaging.is_null() || serialization.is_null() || tasks.is_null() {
                return false;
            }
            if (*messaging).version < 2 || (*serialization).version < 4 || (*tasks).version < 2 {
                return false;
            }
            let handle = (skse.get_plugin_handle)();
            if handle == u32::MAX {
                return false;
            }
            // Registration failure must precede serialization registrations (which cannot be undone).
            if !((*messaging).register_listener)(handle, c"SKSE".as_ptr(), on_message) {
                return false;
            }
            TASKS.store(tasks.cast_mut(), Ordering::Release);
            ((*serialization).set_unique_id)(handle, RECORD);
            ((*serialization).set_revert_callback)(handle, on_revert);
            ((*serialization).set_save_callback)(handle, on_save);
            ((*serialization).set_load_callback)(handle, on_load);
        }
        log("bootstrap loaded; target SE 1.5.97 / SKSE 2.0.20; Magelight not connected");
        true
    })
}

static TASKS: std::sync::atomic::AtomicPtr<Tasks> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

unsafe extern "C" fn on_message(message: *mut Message) {
    guard(|| {
        if message.is_null() {
            return false;
        }
        let message = unsafe { &*message };
        match message.kind {
            2 => {
                reset();
                log("pre-load: invalidated pending task generations");
            }
            3 if !message.data.is_null() => {
                queue_probe();
                log("post-load: queued main-thread probe");
            }
            7 => {
                reset();
                queue_probe();
                log("new game: state reset");
            }
            8 => log("data loaded"),
            _ => {}
        }
        true
    });
}
fn reset() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut state) = STATE.lock() {
        *state = SaveState {
            schema: 1,
            main_thread_checks: 0,
        };
    }
}
unsafe extern "C" fn on_revert(_: *mut Serialization) {
    guard(|| {
        reset();
        log("serialization revert");
        true
    });
}
unsafe extern "C" fn on_save(interface: *mut Serialization) {
    guard(|| {
        if interface.is_null() {
            return false;
        }
        let bytes = match STATE
            .lock()
            .ok()
            .and_then(|state| serde_json::to_vec(&*state).ok())
        {
            Some(bytes) => bytes,
            None => return false,
        };
        let ok = unsafe {
            ((*interface).write_record)(
                RECORD,
                1,
                bytes.as_ptr().cast::<c_void>(),
                bytes.len() as u32,
            )
        };
        log(if ok {
            "serialization save: bootstrap state written"
        } else {
            "serialization save failed"
        });
        ok
    });
}
unsafe extern "C" fn on_load(interface: *mut Serialization) {
    guard(|| {
        reset();
        if interface.is_null() {
            return false;
        }
        let interface = unsafe { &*interface };
        let (mut kind, mut version, mut length) = (0, 0, 0);
        while unsafe { (interface.get_next_record_info)(&mut kind, &mut version, &mut length) } {
            if kind != RECORD {
                continue;
            }
            if version != 1 || length > 1024 * 1024 {
                log("unsupported/oversized bootstrap save record");
                continue;
            }
            let mut bytes = vec![0u8; length as usize];
            if unsafe { (interface.read_record_data)(bytes.as_mut_ptr().cast(), length) } != length
            {
                log("truncated save record");
                return false;
            }
            match serde_json::from_slice::<SaveState>(&bytes) {
                Ok(restored) if restored.schema == 1 => {
                    if let Ok(mut state) = STATE.lock() {
                        *state = restored;
                    }
                    log("serialization load: bootstrap state restored");
                }
                _ => {
                    log("invalid bootstrap state; defaults retained");
                    return false;
                }
            }
        }
        true
    });
}
fn queue_probe() {
    let tasks = TASKS.load(Ordering::Acquire);
    if tasks.is_null() {
        return;
    }
    let task = Box::new(Task {
        vtable: &VTABLE,
        generation: GENERATION.load(Ordering::Acquire),
    });
    unsafe {
        ((*tasks).add_task)(Box::into_raw(task));
    }
}
static VTABLE: TaskVtable = TaskVtable {
    run: run_task,
    dispose: dispose_task,
};
unsafe extern "C" fn run_task(task: *mut Task) {
    guard(|| {
        if task.is_null() || unsafe { (*task).generation } != GENERATION.load(Ordering::Acquire) {
            return false;
        }
        if let Ok(mut state) = STATE.lock() {
            state.main_thread_checks = state.main_thread_checks.saturating_add(1);
        }
        log("main-thread task executed");
        true
    });
}
unsafe extern "C" fn dispose_task(task: *mut Task) {
    guard(|| {
        if !task.is_null() {
            unsafe {
                drop(Box::from_raw(task));
            }
        }
        true
    });
}
