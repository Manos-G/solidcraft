//! Virtual `pthread_key_*` multiplexer for Android.
//!
//! Android's Bionic `libc` caps `pthread_key_create` at 128 keys per process (shared with ART,
//! Vulkan/GLES drivers, and Bionic itself). Because Rust's standard `*-linux-android` targets do
//! not enable native ELF TLS (`target_thread_local`), every `thread_local!` static in Rust allocates
//! its own OS `pthread_key_t` on first access and calls `std::process::abort()` (`SIGABRT`) when
//! `pthread_key_create` returns `EAGAIN`.
//!
//! SolidCraft, SolidCore, and their dependencies declare ~400+ `thread_local!` statics, so the app
//! exhausts Bionic's 128-key table as soon as model evaluation (New Sketch, opening a sample, etc.)
//! runs.
//!
//! `build.rs` passes `-Wl,--wrap=pthread_{key_create,key_delete,getspecific,setspecific}` when
//! linking `libsolidcraft_android.so`. Every call from Rust `std` and all statically linked crates
//! inside `libsolidcraft_android.so` routes here and shares a single real Bionic `pthread_key_t`.
//!
//! **Re-entrancy constraint:** Everything in this module avoids Rust `std` facilities that might
//! touch `thread_local!` (no `std::sync::Mutex`, no `log::*`, no panicking formatting). It uses
//! only atomics, `libc::calloc`/`free`, and `__real_pthread_*`.

use core::ffi::{c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU8, AtomicU64, Ordering};

/// Maximum concurrent virtual TLS keys inside `libsolidcraft_android.so`.
const MAX_KEYS: usize = 4096;
/// POSIX minimum / Bionic destructor pass limit on thread exit.
const PTHREAD_DESTRUCTOR_ITERATIONS: usize = 4;
/// Initial per-thread slot capacity before doubling.
const INITIAL_TABLE_CAP: usize = 64;

const EAGAIN: c_int = 11;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;

type PthreadKey = c_int;
type DtorFn = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn __real_pthread_key_create(key: *mut PthreadKey, destructor: Option<DtorFn>) -> c_int;
    fn __real_pthread_getspecific(key: PthreadKey) -> *mut c_void;
    fn __real_pthread_setspecific(key: PthreadKey, value: *const c_void) -> c_int;
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

struct KeySlot {
    /// Odd = currently allocated (with this unique generation); even = free.
    generation: AtomicU64,
    /// Optional `unsafe extern "C" fn(*mut c_void)` destructor pointer.
    dtor: AtomicPtr<c_void>,
}

impl KeySlot {
    const fn new() -> Self {
        Self { generation: AtomicU64::new(0), dtor: AtomicPtr::new(ptr::null_mut()) }
    }
}

static SLOTS: [KeySlot; MAX_KEYS] = [const { KeySlot::new() }; MAX_KEYS];
/// Spinlock guarding only `pthread_key_create` and `pthread_key_delete` (never held on get/set).
static REGISTRY_LOCK: AtomicBool = AtomicBool::new(false);
/// Next slot index to try first so keys pack densely from 0 upward.
static NEXT_HINT: AtomicU64 = AtomicU64::new(0);

/// State of the single real Bionic `pthread_key_t`: 0 = uninit, 1 = initing, 2 = ready.
static MASTER_STATE: AtomicU8 = AtomicU8::new(0);
static MASTER_KEY: AtomicI32 = AtomicI32::new(0);

#[repr(C)]
struct ThreadEntry {
    generation: u64,
    value: *mut c_void,
}

#[repr(C)]
struct ThreadTable {
    len: usize,
    cap: usize,
    entries: *mut ThreadEntry,
}

#[inline]
fn lock_registry() {
    while REGISTRY_LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        core::hint::spin_loop();
    }
}

#[inline]
fn unlock_registry() {
    REGISTRY_LOCK.store(false, Ordering::Release);
}

/// Ensure the single real Bionic `pthread_key_t` has been created.
fn ensure_master_key() -> Result<PthreadKey, c_int> {
    loop {
        match MASTER_STATE.load(Ordering::Acquire) {
            2 => return Ok(MASTER_KEY.load(Ordering::Relaxed)),
            0 => {
                if MASTER_STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                    let mut raw_key: PthreadKey = 0;
                    // SAFETY: `tls_thread_exit` matches the POSIX destructor ABI and `raw_key` is valid.
                    let rc = unsafe { __real_pthread_key_create(&mut raw_key, Some(tls_thread_exit)) };
                    if rc != 0 {
                        MASTER_STATE.store(0, Ordering::Release);
                        return Err(rc);
                    }
                    MASTER_KEY.store(raw_key, Ordering::Relaxed);
                    MASTER_STATE.store(2, Ordering::Release);
                    return Ok(raw_key);
                }
            }
            _ => core::hint::spin_loop(),
        }
    }
}

/// Destroy all virtual TLS entries for an exiting thread.
///
/// Re-attaches `table` to `MASTER_KEY` while running destructors so any destructor that reads or
/// writes `thread_local!` values sees the same table instead of allocating a duplicate one, then
/// detaches `MASTER_KEY` before freeing `table` so Bionic does not re-invoke this destructor.
unsafe extern "C" fn tls_thread_exit(raw: *mut c_void) {
    if raw.is_null() {
        return;
    }
    let table = raw as *mut ThreadTable;
    let master = MASTER_KEY.load(Ordering::Acquire);
    // SAFETY: `master` was created by `__real_pthread_key_create` and `table` is live until freed below.
    unsafe { __real_pthread_setspecific(master, table as *const c_void) };

    for _ in 0..PTHREAD_DESTRUCTOR_ITERATIONS {
        let mut any_ran = false;
        let mut idx = 0usize;
        // Re-read `(*table).len` and `(*table).entries` each iteration because a destructor may
        // call `pthread_setspecific` and grow the table.
        loop {
            // SAFETY: `table` is thread-private and never mutated concurrently.
            let len = unsafe { (*table).len };
            if idx >= len {
                break;
            }
            // SAFETY: `idx < len <= cap`, and we copy fields out before calling any destructor.
            let (val, entry_gen) = unsafe {
                let entry = (*table).entries.add(idx);
                ((*entry).value, (*entry).generation)
            };
            if !val.is_null() {
                // Clear before invoking the destructor, as required by POSIX.
                // SAFETY: `entry` is valid and thread-private.
                unsafe { (*(*table).entries.add(idx)).value = ptr::null_mut() };

                let slot = &SLOTS[idx];
                let gen_before = slot.generation.load(Ordering::Acquire);
                if (gen_before & 1) == 1 && gen_before == entry_gen {
                    let dtor_raw = slot.dtor.load(Ordering::Acquire);
                    // Re-verify generation in case `pthread_key_delete` raced with our load.
                    if !dtor_raw.is_null() && slot.generation.load(Ordering::Acquire) == entry_gen {
                        // SAFETY: `dtor_raw` was stored from a valid `DtorFn` in `__wrap_pthread_key_create`.
                        let dtor: DtorFn = unsafe { core::mem::transmute(dtor_raw) };
                        // SAFETY: `val` was stored for this exact key generation.
                        unsafe { dtor(val) };
                        any_ran = true;
                    }
                }
            }
            idx += 1;
        }
        if !any_ran {
            break;
        }
    }

    // SAFETY: clear our real Bionic key so Bionic stops calling `tls_thread_exit`, then free memory.
    unsafe {
        __real_pthread_setspecific(master, ptr::null());
        let entries = (*table).entries;
        if !entries.is_null() {
            free(entries as *mut c_void);
        }
        free(table as *mut c_void);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_create(key: *mut PthreadKey, destructor: Option<DtorFn>) -> c_int {
    if key.is_null() {
        return EINVAL;
    }
    if let Err(rc) = ensure_master_key() {
        return rc;
    }

    lock_registry();
    let start = (NEXT_HINT.load(Ordering::Relaxed) as usize) % MAX_KEYS;
    let mut chosen = None;
    for offset in 0..MAX_KEYS {
        let idx = (start + offset) % MAX_KEYS;
        let slot_gen = SLOTS[idx].generation.load(Ordering::Relaxed);
        if (slot_gen & 1) == 0 {
            let dtor_ptr = match destructor {
                Some(f) => f as *mut c_void,
                None => ptr::null_mut(),
            };
            SLOTS[idx].dtor.store(dtor_ptr, Ordering::Release);
            // Wrapping odd generation (avoid 0 if u64 ever wrapped).
            let next_gen = slot_gen.wrapping_add(1) | 1;
            SLOTS[idx].generation.store(next_gen, Ordering::Release);
            NEXT_HINT.store(((idx + 1) % MAX_KEYS) as u64, Ordering::Relaxed);
            chosen = Some(idx);
            break;
        }
    }
    unlock_registry();

    match chosen {
        Some(idx) => {
            // SAFETY: caller passed a valid non-null pointer per POSIX contract.
            unsafe { *key = idx as PthreadKey };
            0
        }
        None => EAGAIN,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_key_delete(key: PthreadKey) -> c_int {
    if key < 0 || (key as usize) >= MAX_KEYS {
        return EINVAL;
    }
    let idx = key as usize;

    lock_registry();
    let slot_gen = SLOTS[idx].generation.load(Ordering::Relaxed);
    if (slot_gen & 1) == 0 {
        unlock_registry();
        return EINVAL;
    }
    // Bump to even first so concurrent `getspecific`/`tls_thread_exit` immediately see it freed,
    // then clear the destructor pointer.
    SLOTS[idx].generation.store(slot_gen.wrapping_add(1), Ordering::Release);
    SLOTS[idx].dtor.store(ptr::null_mut(), Ordering::Release);
    unlock_registry();
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_getspecific(key: PthreadKey) -> *mut c_void {
    if key < 0 || (key as usize) >= MAX_KEYS {
        return ptr::null_mut();
    }
    if MASTER_STATE.load(Ordering::Acquire) != 2 {
        return ptr::null_mut();
    }
    let master = MASTER_KEY.load(Ordering::Relaxed);
    // SAFETY: `master` is initialized and valid for the lifetime of the process.
    let table = unsafe { __real_pthread_getspecific(master) as *mut ThreadTable };
    if table.is_null() {
        return ptr::null_mut();
    }
    let idx = key as usize;
    // SAFETY: `table` is thread-private and non-null.
    let len = unsafe { (*table).len };
    if idx >= len {
        return ptr::null_mut();
    }
    let cur_gen = SLOTS[idx].generation.load(Ordering::Acquire);
    if (cur_gen & 1) == 0 {
        return ptr::null_mut();
    }
    // SAFETY: `idx < len <= cap`.
    let entry = unsafe { &*(*table).entries.add(idx) };
    if entry.generation == cur_gen { entry.value } else { ptr::null_mut() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __wrap_pthread_setspecific(key: PthreadKey, value: *const c_void) -> c_int {
    if key < 0 || (key as usize) >= MAX_KEYS {
        return EINVAL;
    }
    let idx = key as usize;
    let cur_gen = SLOTS[idx].generation.load(Ordering::Acquire);
    if (cur_gen & 1) == 0 {
        return EINVAL;
    }
    if MASTER_STATE.load(Ordering::Acquire) != 2 {
        return EINVAL;
    }
    let master = MASTER_KEY.load(Ordering::Relaxed);
    // SAFETY: `master` is initialized and valid.
    let mut table = unsafe { __real_pthread_getspecific(master) as *mut ThreadTable };
    if table.is_null() {
        if value.is_null() {
            return 0;
        }
        // SAFETY: zero-initialized allocation for `ThreadTable`.
        table = unsafe { calloc(1, core::mem::size_of::<ThreadTable>()) as *mut ThreadTable };
        if table.is_null() {
            return ENOMEM;
        }
        // SAFETY: store our new thread-private table in the real Bionic key.
        let rc = unsafe { __real_pthread_setspecific(master, table as *const c_void) };
        if rc != 0 {
            unsafe { free(table as *mut c_void) };
            return rc;
        }
    }

    // SAFETY: `table` is non-null and thread-private.
    let cap = unsafe { (*table).cap };
    if idx >= cap {
        let needed = idx + 1;
        let mut new_cap = if cap == 0 { INITIAL_TABLE_CAP } else { cap };
        while new_cap < needed {
            new_cap = (new_cap * 2).min(MAX_KEYS);
        }
        // SAFETY: zero-initialized entries array (generation 0 never matches live odd generations).
        let new_entries = unsafe { calloc(new_cap, core::mem::size_of::<ThreadEntry>()) as *mut ThreadEntry };
        if new_entries.is_null() {
            return ENOMEM;
        }
        unsafe {
            let old_entries = (*table).entries;
            let old_len = (*table).len;
            if !old_entries.is_null() {
                if old_len > 0 {
                    ptr::copy_nonoverlapping(old_entries, new_entries, old_len);
                }
                free(old_entries as *mut c_void);
            }
            (*table).entries = new_entries;
            (*table).cap = new_cap;
        }
    }

    // SAFETY: `idx < (*table).cap`.
    unsafe {
        if idx >= (*table).len {
            (*table).len = idx + 1;
        }
        *(*table).entries.add(idx) = ThreadEntry { generation: cur_gen, value: value as *mut c_void };
    }
    0
}
