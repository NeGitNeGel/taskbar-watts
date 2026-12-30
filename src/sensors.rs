use std::ffi::c_void;
use std::time::Instant;

type H = *const c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: H, flags: u32) -> H;
    fn GetProcAddress(module: H, name: *const u8) -> H;
}

#[link(name = "powrprof")]
extern "system" {
    fn CallNtPowerInformation(level: i32, input: H, in_len: u32,
                              output: *mut [u32; 8], out_len: u32) -> i32;
}

/// PawnIO's signed IntelMSR module, unmodified (LGPL-2.1, see third_party)
const INTEL: &[u8] = include_bytes!("../third_party/PawnIO.Modules/IntelMSR.bin");
/// The AMDFamily17 module for Ryzen (families 17h-1Ah), unmodified, same licence
const AMD: &[u8] = include_bytes!("../third_party/PawnIO.Modules-0.2.12/AMDFamily17.bin");

/// (module, power unit register, package energy counter)
const VENDORS: [(&[u8], u64, u64); 2] =
    [(INTEL, 0x606, 0x611), (AMD, 0xC001_0299, 0xC001_029B)];

type Execute = unsafe extern "system" fn(H, *const u8, *const u64, usize,
                                         *mut u64, usize, *mut usize) -> i32;

fn load(path: &str) -> H {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    // load only from a full path or from System32
    let flags = if path.contains('\\') { 0x100 | 0x800 } else { 0x800 };
    unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null(), flags) }
}

macro_rules! symbol {
    ($module:expr, $name:literal, $ty:ty) => {{
        let p = GetProcAddress($module, concat!($name, "\0").as_ptr());
        if p.is_null() {
            return None;
        }
        std::mem::transmute::<H, $ty>(p)
    }};
}

/// The energy counter of the processor package
struct Cpu {
    handle: H,
    execute: Execute,
    joules_per_tick: f64,
    energy: u64,
    last: u32,
    at: Instant,
}

impl Cpu {
    unsafe fn open() -> Option<Cpu> {
        VENDORS.iter().find_map(|&(module, unit, energy)| Cpu::try_open(module, unit, energy))
    }

    unsafe fn try_open(module: &[u8], unit: u64, energy: u64) -> Option<Cpu> {
        let dll = load(r"C:\Program Files\PawnIO\PawnIOLib.dll");
        if dll.is_null() {
            return None;
        }
        let open = symbol!(dll, "pawnio_open", unsafe extern "system" fn(*mut H) -> i32);
        let load_module = symbol!(dll, "pawnio_load",
                                  unsafe extern "system" fn(H, *const u8, usize) -> i32);
        let execute = symbol!(dll, "pawnio_execute", Execute);
        let close = symbol!(dll, "pawnio_close", unsafe extern "system" fn(H) -> i32);
        let mut handle: H = std::ptr::null();
        if open(&mut handle) < 0 {
            return None;
        }
        // the module of the other vendor refuses to load
        let mut cpu = Cpu { handle, execute, joules_per_tick: 0.0, energy, last: 0, at: Instant::now() };
        let ready = load_module(handle, module.as_ptr(), module.len()) >= 0;
        match (ready.then(|| cpu.msr(unit)).flatten(), ready.then(|| cpu.msr(energy)).flatten()) {
            (Some(units), Some(last)) => {
                cpu.joules_per_tick = 0.5f64.powi(((units >> 8) & 0x1F) as i32);
                cpu.last = last as u32;
                Some(cpu)
            }
            _ => {
                close(handle);
                None
            }
        }
    }

    fn msr(&self, register: u64) -> Option<u64> {
        let (mut out, mut count) = (0u64, 0usize);
        let status = unsafe {
            (self.execute)(self.handle, b"ioctl_read_msr\0".as_ptr(), &register, 1,
                           &mut out, 1, &mut count)
        };
        (status >= 0 && count == 1).then_some(out)
    }

    fn watt(&mut self) -> Option<f64> {
        let now = self.msr(self.energy)? as u32;
        let seconds = self.at.elapsed().as_secs_f64();
        let joules = f64::from(now.wrapping_sub(self.last)) * self.joules_per_tick;
        self.last = now;
        self.at = Instant::now();
        (seconds > 0.2).then(|| joules / seconds)
    }
}

/// NVML is only open while plugged in: waking the card on battery would cost power.
struct Gpu {
    shutdown: unsafe extern "C" fn() -> i32,
    power: unsafe extern "C" fn(H, *mut u32) -> i32,
    device: H,
}

impl Gpu {
    unsafe fn open() -> Option<Gpu> {
        let dll = load("nvml.dll");
        if dll.is_null() {
            return None;
        }
        let init = symbol!(dll, "nvmlInit_v2", unsafe extern "C" fn() -> i32);
        let shutdown = symbol!(dll, "nvmlShutdown", unsafe extern "C" fn() -> i32);
        let by_index = symbol!(dll, "nvmlDeviceGetHandleByIndex_v2",
                               unsafe extern "C" fn(u32, *mut H) -> i32);
        let power = symbol!(dll, "nvmlDeviceGetPowerUsage",
                            unsafe extern "C" fn(H, *mut u32) -> i32);
        let mut device: H = std::ptr::null();
        if init() != 0 {
            return None;
        }
        if by_index(0, &mut device) != 0 {
            shutdown();
            return None;
        }
        Some(Gpu { shutdown, power, device })
    }

    fn watt(&self) -> Option<f64> {
        let mut mw = 0;
        (unsafe { (self.power)(self.device, &mut mw) } == 0).then(|| f64::from(mw) / 1000.0)
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { (self.shutdown)() };
    }
}

fn battery_watt() -> Option<f64> {
    // SYSTEM_BATTERY_STATE: the 4th byte is "discharging", the 5th word is mW (signed)
    let mut state = [0u32; 8];
    let ok = unsafe { CallNtPowerInformation(5, std::ptr::null(), 0, &mut state, 32) } == 0;
    let rate = state[4] as i32;
    (ok && state[0] >> 24 != 0 && rate != 0 && rate != i32::MIN)
        .then(|| f64::from(rate.unsigned_abs()) / 1000.0)
}

pub struct Reading {
    pub watt: Option<f64>,
    /// true: the whole computer (from the battery)
    pub total: bool,
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
}

pub struct Sensors {
    cpu: Option<Cpu>,
    gpu: Option<Gpu>,
    /// tries left, in case the driver isn't ready yet at sign-in
    retries: u32,
}

impl Sensors {
    pub fn new() -> Self {
        Sensors { cpu: unsafe { Cpu::open() }, gpu: None, retries: 30 }
    }

    pub fn read(&mut self) -> Reading {
        if self.cpu.is_none() && self.retries > 0 {
            self.retries -= 1;
            self.cpu = unsafe { Cpu::open() };
        }
        // read on battery too, so the average isn't stale when the charger is back
        let cpu = self.cpu.as_mut().and_then(Cpu::watt);
        if let Some(w) = battery_watt() {
            self.gpu = None;
            return Reading { watt: Some(w), total: true, cpu, gpu: None };
        }
        if self.gpu.is_none() {
            self.gpu = unsafe { Gpu::open() };
        }
        let gpu = self.gpu.as_ref().and_then(Gpu::watt);
        let watt = match (cpu, gpu) {
            (None, None) => None,
            (c, g) => Some(c.unwrap_or(0.0) + g.unwrap_or(0.0)),
        };
        Reading { watt, total: false, cpu, gpu }
    }
}
