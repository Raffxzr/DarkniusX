//! Performance profile (gaming); follows the step order in [`super::common`].

use super::common::{
    apply_common_tweaks, apply_cpu_freq, apply_drop_caches, apply_touchpanel,
    clear_background_apps_if_enabled, BlockIoTweaks, CommonTweaks, CpuFreqMode,
};
use crate::chipsets::{apply_chipset, ChipsetProfile};
use crate::utils::*;

const BLOCK_IO: BlockIoTweaks = BlockIoTweaks {
    read_ahead_kb: "32",
    nr_requests: "32",
};

const TWEAKS: CommonTweaks = CommonTweaks {
    vfs_cache_pressure: "80",
    drop_caches: Some("3"),
    power_efficient: "N",
    stune_boost: "1",
    stune_boost_enabled: "1",
    stune_prefer_idle: "1",
    uclamp_top_min: "20",
    uclamp_top_latency_sensitive: "1",
    uclamp_fg_min: "0",
    uclamp_bg_max: "50",
    restrict_bg_cpuset: true,
    battery_saver: "0",
    battery_saver_bool: "N",
    split_lock_mitigate: "0",
    sched_features: &["NEXT_BUDDY", "NO_TTWU_QUEUE"],
    block_io: Some(BLOCK_IO),
};

pub fn performance_profile() {
    if is_tweak_disabled() {
        return;
    }

    let lite_mode = get_litemode();

    let c = cfg();
    let cpu_gov = first_or(&[&c.custom_performance_cpu_gov], "powersave");
    let io_scheduler = first_or(
        &[
            &c.custom_performance_io,
            &c.custom_default_io,
            &c.default_io,
        ],
        "none",
    );
    let mali_gov = first_non_empty(&[
        &c.custom_performance_mali_gov,
        &c.custom_default_mali_gov,
        &c.default_mali_gov,
    ]);

    apply_custom_governor_io(&cpu_gov, &io_scheduler, &mali_gov);

    apply_cpu_freq(CpuFreqMode::MaxAvailable);

    if !lite_mode {
        log_info("cpu", "set freq mode=max_available");
    } else {
        log_info("cpu", "set freq mode=normal");
    }

    apply_common_tweaks(&TWEAKS);

    apply_touchpanel(true);

    clear_background_apps_if_enabled();

    if !lite_mode {
        apply_chipset(ChipsetProfile::Performance);
    }

    // Drop caches last so page-cache eviction does not stall earlier writes.
    apply_drop_caches(TWEAKS.drop_caches);

    log_info("profiles", "performance profile applied");
}
