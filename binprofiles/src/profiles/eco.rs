//! Eco profile (power saving); follows the step order in [`super::common`].

use super::common::{apply_common_tweaks, apply_cpu_freq, apply_touchpanel, CommonTweaks, CpuFreqMode};
use crate::chipsets::{apply_chipset, ChipsetProfile};
use crate::utils::*;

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
    uclamp_bg_max: "50",
    restrict_bg_cpuset: true,
    battery_saver: "1",
    battery_saver_bool: "Y",
    split_lock_mitigate: "1",
    sched_features: &["NO_NEXT_BUDDY", "NO_TTWU_QUEUE"],
    block_io: None,
};

pub fn eco_mode() {
    if is_tweak_disabled() {
        return;
    }

    let c = cfg();
    let cpu_gov = first_or(&[&c.custom_powersave_cpu_gov], "powersave");
    let io_scheduler = first_or(&[&c.custom_powersave_io], "none");
    let mali_gov = first_non_empty(&[
        &c.custom_powersave_mali_gov,
        &c.custom_default_mali_gov,
        &c.default_mali_gov,
    ]);

    apply_custom_governor_io(&cpu_gov, &io_scheduler, &mali_gov);

    apply_cpu_freq(CpuFreqMode::Normal);

    log_info("cpu", "set freq mode=low");

    apply_common_tweaks(&TWEAKS);

    apply_touchpanel(false);

    apply_chipset(ChipsetProfile::Powersave);

    log_info("profiles", "eco profile applied");
}
