//! Live watts on the Windows taskbar, next to the battery icon. No external crates.
//! On battery: the power drawn from the battery (the whole computer).
//! Plugged in: processor package (RAPL through PawnIO) + NVIDIA card. That is not the total.
#![windows_subsystem = "windows"]

mod bar;
mod log;
mod sensors;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut sensors = sensors::Sensors::new();
    // for testing: taskbar-watts.exe --log file
    if args.len() == 3 && args[1] == "--log" {
        let mut out = String::new();
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let r = sensors.read();
            out += &format!("watt={:?} total={} cpu={:?} gpu={:?}\n", r.watt, r.total, r.cpu, r.gpu);
        }
        let _ = std::fs::write(&args[2], out);
        return;
    }
    bar::run(sensors);
}
