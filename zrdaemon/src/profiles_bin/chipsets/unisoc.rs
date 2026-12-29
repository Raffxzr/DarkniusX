use crate::profiles_bin::utils::*;
use std::path::Path;

pub fn unisoc_balance() {
    if let Some(path) = find_sysfs_nodes_by_suffix(Path::new("/sys/class/devfreq"), ".gpu", 0)
        .into_iter()
        .next()
    {
        if let Some(p_str) = path.to_str() {
            devfreq_unlock(p_str);
        }
    }
}

pub fn unisoc_performance() {
    let lite_mode = get_litemode();
    if let Some(path) = find_sysfs_nodes_by_suffix(Path::new("/sys/class/devfreq"), ".gpu", 0)
        .into_iter()
        .next()
    {
        if let Some(p_str) = path.to_str() {
            if lite_mode { devfreq_mid_perf(p_str); } else { devfreq_max_perf(p_str); }
        }
    }
}

pub fn unisoc_powersave() {
    if let Some(path) = find_sysfs_nodes_by_suffix(Path::new("/sys/class/devfreq"), ".gpu", 0)
        .into_iter()
        .next()
    {
        if let Some(p_str) = path.to_str() {
            devfreq_min_perf(p_str);
        }
    }
}
