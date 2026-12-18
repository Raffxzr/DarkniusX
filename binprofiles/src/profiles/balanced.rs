//! Balanced profile (daily use); follows the step order in [`super::common`].

use super::common::{
    apply_common_tweaks, apply_cpu_freq, apply_touchpanel, BlockIoTweaks, CommonTweaks,
    CpuFreqMode,
};
use crate::chipsets::{apply_chipset, ChipsetProfile};
use crate::utils::*;

const BLOCK_IO: BlockIoTweaks = BlockIoTweaks {
    read_ahead_kb: "128",
    nr_requests: "64",
};

const TWEAKS: CommonTweaks = CommonTweaks {
    vfs_cache_pressure: "120",
    drop_caches: None,
    power_efficient: "Y",
    stune_boost: "0",
    stune_boost_enabled: "0",
    stune_prefer_idle: "0",
    uclamp_top_min: "0",
    uclamp_top_latency_sensitive: "0",
    uclamp_fg_min: "0",
    uclamp_bg_max: "max",
    restrict_bg_cpuset: false,
    battery_saver: "0",
    battery_saver_bool: "N",
    split_lock_mitigate: "1",
    sched_features: &["NEXT_BUDDY", "TTWU_QUEUE"],
    block_io: Some(BLOCK_IO),
};

pub fn balanced_profile() {
    if is_tweak_disabled() {
        return;
    }

    let c = cfg();
    let cpu_gov = first_or(
        &[&c.custom_default_cpu_gov, &c.default_cpu_gov],
        "schedutil",
    );
    let io_scheduler = first_or(
        &[&c.custom_default_io, &c.default_io],
        "none",
    );
    let mali_gov = first_non_empty(&[
        &c.custom_default_mali_gov,
        &c.default_mali_gov,
    ]);

    apply_custom_governor_io(&cpu_gov, &io_scheduler, &mali_gov);

    apply_cpu_freq(CpuFreqMode::Normal);

    if c.freq_offset == "Disabled" || c.freq_offset.is_empty() {
        log_info("cpu", "set freq mode=normal");
    } else {
        log_info("cpu", "set freq mode=normal_selected");
    }

    apply_common_tweaks(&TWEAKS);

    apply_touchpanel(false);

    apply_chipset(ChipsetProfile::Balanced);

    log_info("profiles", "balanced profile applied");
}
