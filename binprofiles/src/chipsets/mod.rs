//! Chipset-specific tweaks dispatched by `cfg().soc_type`.
//! Each chipset's three profile variants write nodes in the same order, changing only values.

pub mod exynos;
pub mod mediatek;
pub mod snapdragon;
pub mod tensor;
pub mod unisoc;

use crate::utils::cfg;

#[derive(Clone, Copy, Debug)]
pub enum ChipsetProfile {
    Balanced,
    Performance,
    Powersave,
}

type ChipsetFns = (fn(), fn(), fn());

pub fn apply_chipset(profile: ChipsetProfile) {
    let soc = cfg().soc_type.unwrap_or(0);

    let (balanced, performance, powersave): ChipsetFns = match soc {
        1 => (
            mediatek::mediatek_balance,
            mediatek::mediatek_performance,
            mediatek::mediatek_powersave,
        ),
        2 => (
            snapdragon::snapdragon_balance,
            snapdragon::snapdragon_performance,
            snapdragon::snapdragon_powersave,
        ),
        3 => (
            exynos::exynos_balance,
            exynos::exynos_performance,
            exynos::exynos_powersave,
        ),
        4 => (
            unisoc::unisoc_balance,
            unisoc::unisoc_performance,
            unisoc::unisoc_powersave,
        ),
        5 => (
            tensor::tensor_balance,
            tensor::tensor_performance,
            tensor::tensor_powersave,
        ),
        _ => return,
    };

    match profile {
        ChipsetProfile::Balanced => balanced(),
        ChipsetProfile::Performance => performance(),
        ChipsetProfile::Powersave => powersave(),
    }
}
