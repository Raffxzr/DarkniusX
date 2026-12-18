use std::io;
use std::fs;
use std::path::Path;
use super::android_ffi::Logger;
use super::constants::*;

// MTK coordinated SoC DVFS actuator (/sys/kernel/helio-dvfsrc); scales CPU, GPU, cache, and DDR with the vendor stack.
// Higher VCORE OPP index caps performance lower; OPP 0 releases to full performance.

pub struct DvfsrcActuator {
    pub available: bool,
    opp_count: u32,
    last_opp: Option<u32>,
}

impl DvfsrcActuator {
    pub fn new(logger: &Logger) -> Self {
        let base = Path::new(DVFSRC_SYSFS_PATH);
        let req = base.join("dvfsrc_req_vcore_opp");
        if !base.exists() || !req.exists() {
            logger.info("DVFSRC actuator unavailable: helio-dvfsrc node not found");
            return DvfsrcActuator { available: false, opp_count: 0, last_opp: None };
        }

        let opp_count = fs::read_to_string(base.join("dvfsrc_num_opps"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);

        if opp_count == 0 {
            logger.info("DVFSRC actuator unavailable: no OPP table");
            return DvfsrcActuator { available: false, opp_count: 0, last_opp: None };
        }

        logger.info(&format!("DVFSRC actuator ready: {} OPP levels", opp_count));
        DvfsrcActuator { available: true, opp_count, last_opp: None }
    }

    /// Maps intensity 0..1 to OPP index (0 = release, max = lowest power).
    fn opp_for_intensity(&self, intensity: f32) -> u32 {
        if self.opp_count == 0 {
            return 0;
        }
        let i = intensity.clamp(0.0, 1.0);
        // Deadband faint requests to OPP 0 before rounding to the nearest OPP.
        if i < DVFSRC_FLOOR {
            return 0;
        }
        let idx = (i * (self.opp_count - 1) as f32).round() as u32;
        idx.min(self.opp_count - 1)
    }

    pub fn apply(&mut self, intensity: f32, logger: &Logger) -> io::Result<()> {
        if !self.available {
            return Ok(());
        }
        let opp = self.opp_for_intensity(intensity);

        // Skip redundant sysfs writes when the requested OPP is unchanged.
        if self.last_opp == Some(opp) {
            return Ok(());
        }

        let req = Path::new(DVFSRC_SYSFS_PATH).join("dvfsrc_req_vcore_opp");
        fs::write(&req, opp.to_string())?;
        self.last_opp = Some(opp);
        logger.debug(&format!("DVFSRC request OPP {} (intensity {:.2})", opp, intensity));
        Ok(())
    }
}


