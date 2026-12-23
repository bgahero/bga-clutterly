use serde::{Deserialize, Serialize};
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskHealth {
    pub name: String,
    pub mount: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemHealth {
    pub cpu_usage: f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub disks: Vec<DiskHealth>,
    pub primary_disk: Option<DiskHealth>,
}

pub struct HealthMonitor {
    system: System,
    disks: Disks,
}

impl HealthMonitor {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        system.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        Self { system, disks }
    }

    pub fn refresh(&mut self) -> SystemHealth {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks.refresh(true);

        let mut disks = Vec::new();
        for disk in self.disks.list() {
            let total = disk.total_space();
            let available = disk.available_space();
            disks.push(DiskHealth {
                name: disk.name().to_string_lossy().to_string(),
                mount: disk.mount_point().display().to_string(),
                total_bytes: total,
                available_bytes: available,
                used_bytes: total.saturating_sub(available),
            });
        }
        let primary_disk = disks
            .iter()
            .find(|d| d.mount == "C:\\" || d.mount == "C:/" || d.mount == "/")
            .cloned()
            .or_else(|| disks.first().cloned());

        SystemHealth {
            cpu_usage: self.system.global_cpu_usage(),
            ram_used_bytes: self.system.used_memory(),
            ram_total_bytes: self.system.total_memory(),
            disks,
            primary_disk,
        }
    }
}

impl Default for HealthMonitor {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RecycleBinInfo {
    pub bytes: u64,
    pub items: u64,
}

pub fn recycle_bin_info() -> RecycleBinInfo {
    #[cfg(windows)]
    {
        windows_recycle_bin_info()
    }
    #[cfg(not(windows))]
    {
        RecycleBinInfo::default()
    }
}

pub fn empty_recycle_bin() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_empty_recycle_bin()
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

#[cfg(windows)]
fn windows_recycle_bin_info() -> RecycleBinInfo {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) } {
        Ok(()) => RecycleBinInfo {
            bytes: info.i64Size.max(0) as u64,
            items: info.i64NumItems.max(0) as u64,
        },
        Err(_) => RecycleBinInfo::default(),
    }
}

#[cfg(windows)]
fn windows_empty_recycle_bin() -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };

    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    match unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) } {
        Ok(()) => Ok(()),
        Err(err) if err.code().0 as u32 == 0x8000_FFFF => Ok(()),
        Err(err) => Err(format!("Could not empty the Recycle Bin: {err}")),
    }
}

pub fn temp_usage_bytes(env: &crate::paths::ScanEnv) -> u64 {
    crate::scanner::directory_size(&env.user_temp) + crate::scanner::directory_size(&env.windows_temp)
}
