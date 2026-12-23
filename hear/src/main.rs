//! What a program without a package may hear of notifications, what wakes it, and what listening costs.
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::core::*;

fn cost(what: &str) {
    unsafe {
        std::thread::sleep(Duration::from_millis(400));
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
        std::thread::sleep(Duration::from_millis(400));
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), m.cb);
        println!("memory {what}: {:.1} MB in use, {:.1} MB in all", m.PrivateWorkingSetSize as f64 / 1048576.0, m.PrivateUsage as f64 / 1048576.0);
    }
}
fn words(n: &UserNotification) -> Result<(String, String, String)> {
    let i = n.AppInfo()?;
    let (name, id) = (i.DisplayInfo()?.DisplayName()?.to_string_lossy(), i.AppUserModelId()?.to_string_lossy());
    let t: Vec<String> = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string_lossy()).collect();
    Ok((name, id, t.join(" | ")))
}
/// 0: not quiet, 1: only important ones, 2: only alarms. Windows has no documented way to ask.
fn quiet() -> Option<u32> {
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, s!("NtQueryWnfStateData"))?;
        let f: unsafe extern "system" fn(*const u64, *const u8, *const u8, *mut u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(f);
        let (name, mut stamp, mut v, mut n) = (0x0D83063EA3BF1C75u64, 0u32, 0u32, 4u32);
        let r = f(&name, std::ptr::null(), std::ptr::null(), &mut stamp, &mut v, &mut n);
        println!("quiet: {r:x} stamp {stamp} value {v} size {n}");
        (r == 0).then_some(v)
    }
}
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("quiet") { quiet(); return Ok(()) }
    let from = Instant::now();
    let secs: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(14.0);
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()?; }
    cost("at first");
    let l = UserNotificationListener::Current()?;
    println!("access before asking: {:?}", l.GetAccessStatus());
    println!("access after asking: {:?}", l.RequestAccessAsync().and_then(|a| a.join()));
    println!("event: {:?}", l.NotificationChanged(&TypedEventHandler::new(move |_, _| { println!("{:.3} EVENT", from.elapsed().as_secs_f32()); Ok(()) })));
    cost("with the listener");
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Registry::*;
        let mut k = HKEY::default();
        println!("key: {:?}", RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"), None, KEY_NOTIFY | KEY_READ, &mut k));
        loop {
            let r = RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, None, false);
            println!("{:.3} registry {r:?}", from.elapsed().as_secs_f32());
            if r.is_err() { break }
        }
    });
    cost("with the registry watched");
    let mut seen: Vec<u32> = vec![];
    let mut first = true;
    let (mut spent, mut n) = (Duration::ZERO, 0);
    while from.elapsed().as_secs_f32() < secs {
        let t = Instant::now();
        match l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
            Ok(all) => for i in &all { let id = i.Id()?; if !seen.contains(&id) { seen.push(id); println!("{:.3} {} {id}: {:?}", from.elapsed().as_secs_f32(), if first { "was there" } else { "NEW" }, words(&i)) } },
            Err(e) => { println!("asking: {e:?}"); std::thread::sleep(Duration::from_secs(1)) }
        }
        first = false; spent += t.elapsed(); n += 1;
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("asking took {:.1} ms each time", spent.as_secs_f64() * 1000.0 / n as f64);
    cost("after asking for a while");
    {
        use windows::Devices::Bluetooth::*; use windows::Devices::Enumeration::*;
        let mut r = HANDLE::default();
        let p = windows::Win32::Devices::Bluetooth::BLUETOOTH_FIND_RADIO_PARAMS { dwSize: 4 };
        println!("radio: {:?}", unsafe { windows::Win32::Devices::Bluetooth::BluetoothFindFirstRadio(&p, &mut r) }.map(|_| ()));
        cost("having looked for a radio");
        let q = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected);
        println!("query: {q:?}");
        if let Ok(q) = q {
            let none = windows::Foundation::Collections::IIterable::<HSTRING>::from(Vec::<HSTRING>::new());
            let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&q, &none, DeviceInformationKind::AssociationEndpoint);
            println!("watcher: {:?}", w.as_ref().map(|_| ()));
            if let Ok(w) = w { let _ = w.Added(&TypedEventHandler::new(|_, _| Ok(()))); println!("start {:?}", w.Start()); std::thread::sleep(Duration::from_secs(2)); cost("with a Bluetooth watcher"); }
        }
    }
    Ok(())
}
