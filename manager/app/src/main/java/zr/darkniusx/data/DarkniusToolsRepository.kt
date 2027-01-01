/*
 * Copyright (C) 2026 Raffxzr
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

package zr.darkniusx.data

import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.serializer
import zr.darkniusx.ui.util.RootUtils
import java.util.Locale

class ToolCommandException(message: String) : Exception(message)

@Serializable
data class ToolEnvelope(
    val ok: Boolean = false,
    val data: JsonElement? = null,
    val error: String? = null
)

@Serializable
data class LodStatus(
    val level: Int = 0,
    val scope: String = "selected",
    val packages: List<String> = emptyList(),
    @SerialName("active_flag") val activeFlag: String? = null,
    @SerialName("effective_active") val effectiveActive: Boolean = false
)

@Serializable
data class FlushResult(
    val mode: String = "safe",
    @SerialName("before_available_kb") val beforeAvailableKb: Long = 0L,
    @SerialName("after_available_kb") val afterAvailableKb: Long = 0L,
    @SerialName("reclaimed_kb") val reclaimedKb: Long = 0L,
    @SerialName("before_available_mb") val beforeAvailableMb: Long = 0L,
    @SerialName("after_available_mb") val afterAvailableMb: Long = 0L,
    @SerialName("reclaimed_mb") val reclaimedMb: Long = 0L,
    @SerialName("mem_total_mb") val memTotalMb: Long = 0L,
    @SerialName("killed_processes") val killedProcesses: Int = 0,
    @SerialName("force_stopped_packages") val forceStoppedPackages: List<String> = emptyList(),
    @SerialName("skipped_protected") val skippedProtected: Int = 0,
    @SerialName("drop_caches_ok") val dropCachesOk: Boolean = false,
    @SerialName("compact_memory_ok") val compactMemoryOk: Boolean = false,
    @SerialName("notification_posted") val notificationPosted: Boolean = false,
    val timestamp: String = ""
)

@Serializable
data class FlushStatus(
    @SerialName("mem_total_kb") val memTotalKb: Long = 0L,
    @SerialName("mem_available_kb") val memAvailableKb: Long = 0L,
    @SerialName("mem_used_kb") val memUsedKb: Long = 0L,
    @SerialName("mem_total_mb") val memTotalMb: Long = 0L,
    @SerialName("mem_available_mb") val memAvailableMb: Long = 0L,
    @SerialName("mem_used_mb") val memUsedMb: Long = 0L,
    @SerialName("whitelist_count") val whitelistCount: Int = 0,
    val whitelist: List<String> = emptyList(),
    @SerialName("last_flush") val lastFlush: FlushResult? = null
)

@Serializable
data class FlushWhitelistListResponse(
    val packages: List<String> = emptyList(),
    val count: Int = 0
)

@Serializable
data class FlushWhitelistToggleResponse(
    @SerialName("package") val packageName: String = "",
    val whitelisted: Boolean = false,
    val packages: List<String> = emptyList(),
    val count: Int = 0
)

@Serializable
data class FocusConfig(
    val mode: String = "off",
    val strict: Boolean = true,
    val whitelist: List<String> = emptyList()
)

@Serializable
data class FocusRuntimeState(
    val engaged: Boolean = false,
    val reason: String = "",
    @SerialName("active_game") val activeGame: String? = null,
    @SerialName("session_override") val sessionOverride: Boolean? = null,
    @SerialName("restricted_count") val restrictedCount: Int = 0,
    @SerialName("force_stopped_count") val forceStoppedCount: Int = 0,
    @SerialName("last_updated") val lastUpdated: String = ""
)

@Serializable
data class FocusStatus(
    val config: FocusConfig = FocusConfig(),
    val runtime: FocusRuntimeState = FocusRuntimeState()
)

@Serializable
data class FocusWhitelistToggleResponse(
    @SerialName("package") val packageName: String = "",
    val whitelisted: Boolean = false,
    val packages: List<String> = emptyList(),
    val count: Int = 0
)

@Serializable
data class CleanerLastRun(
    val timestamp: String = "",
    @SerialName("files_removed") val filesRemoved: Long = 0L,
    @SerialName("bytes_reclaimed") val bytesReclaimed: Long = 0L,
    val trigger: String = "manual"
)

@Serializable
data class CleanerStatus(
    @SerialName("interval_minutes") val intervalMinutes: Long = 0L,
    val enabled: Boolean = false,
    @SerialName("excluded_packages") val excludedPackages: List<String> = emptyList(),
    @SerialName("last_run") val lastRun: CleanerLastRun? = null
)

@Serializable
data class FstrimPartitionResult(
    val path: String = "",
    val status: String = "",
    @SerialName("trimmed_bytes") val trimmedBytes: Long = 0L,
    val method: String = "none"
)

@Serializable
data class FstrimLastRun(
    val timestamp: String = "",
    val ok: Boolean = false,
    @SerialName("trimmed_bytes") val trimmedBytes: Long = 0L,
    val partitions: List<FstrimPartitionResult> = emptyList()
)

@Serializable
data class FstrimStatus(
    @SerialName("target_partitions") val targetPartitions: List<String> = emptyList(),
    @SerialName("writable_mounts") val writableMounts: List<String> = emptyList(),
    @SerialName("last_run") val lastRun: FstrimLastRun? = null
)

@Serializable
data class DozeStatus(
    @SerialName("gms_doze_enabled") val gmsDozeEnabled: Boolean = false,
    @SerialName("deep_sleep_enabled") val deepSleepEnabled: Boolean = false,
    @SerialName("screen_off_delay_secs") val screenOffDelaySecs: Long = 60L,
    @SerialName("patched_overlays") val patchedOverlays: List<String> = emptyList(),
    @SerialName("patched_count") val patchedCount: Int = 0,
    @SerialName("runtime_gms_restricted") val runtimeGmsRestricted: Boolean? = null
)

@Serializable
data class AndroidUserInfo(
    val id: Int = 0,
    val name: String = "",
    val running: Boolean = false
)

@Serializable
data class UsersListResponse(
    val users: List<AndroidUserInfo> = emptyList()
)

@Serializable
data class AppPackageEntry(
    @SerialName("package") val packageName: String = "",
    @SerialName("is_system") val isSystem: Boolean = false,
    val frozen: Boolean = false,
    val debloated: Boolean = false,
    val masked: Boolean = false,
    @SerialName("apk_path") val apkPath: String? = null
)

@Serializable
data class AppsListResponse(
    @SerialName("user_id") val userId: Int = 0,
    @SerialName("root_manager") val rootManager: String = "kernelsu",
    val packages: List<AppPackageEntry> = emptyList()
)

@Serializable
data class FreezeResponse(
    @SerialName("package") val packageName: String = "",
    @SerialName("user_id") val userId: Int = 0,
    val frozen: Boolean = false
)

@Serializable
data class DebloatResponse(
    @SerialName("package") val packageName: String = "",
    @SerialName("user_id") val userId: Int = 0,
    @SerialName("root_manager") val rootManager: String = "kernelsu",
    val masked: Boolean = false,
    @SerialName("reboot_required") val rebootRequired: Boolean = false,
    @SerialName("apk_dir") val apkDir: String = ""
)

@Serializable
data class RestoreResponse(
    @SerialName("package") val packageName: String = "",
    @SerialName("user_id") val userId: Int = 0,
    val restored: Boolean = false,
    @SerialName("mask_removed") val maskRemoved: Boolean = false,
    @SerialName("reboot_required") val rebootRequired: Boolean = false,
    @SerialName("removed_orphan_entry") val removedOrphanEntry: Boolean = false
)

@Serializable
data class ExperimentalStatus(
    @SerialName("game_spoofer") val gameSpoofer: Boolean = false,
    @SerialName("thermal_killer") val thermalKiller: Boolean = false
)

@Serializable
data class ThermalKillerConfig(
    val version: Int = 1,
    val mode: String = "off",
    @SerialName("zone_action") val zoneAction: String = "disable",
    @SerialName("spoof_temp_c") val spoofTempC: Int = 32,
    @SerialName("stop_services") val stopServices: Boolean = true,
    @SerialName("soc_unlock") val socUnlock: Boolean = true,
    val policy: String = "default",
    @SerialName("disable_kernel_panic") val disableKernelPanic: Boolean = false,
    @SerialName("safety_enabled") val safetyEnabled: Boolean = true,
    @SerialName("safety_temp_c") val safetyTempC: Int = 46,
    val packages: List<String> = emptyList()
)

@Serializable
data class ThermalRuntimeStatus(
    val engaged: Boolean = false,
    val reason: String = "",
    @SerialName("active_package") val activePackage: String? = null,
    @SerialName("safety_tripped") val safetyTripped: Boolean = false,
    @SerialName("safety_tripped_temp_c") val safetyTrippedTempC: Float? = null,
    @SerialName("safety_sensor_unavailable") val safetySensorUnavailable: Boolean = false,
    @SerialName("battery_temp_c") val batteryTempC: Float? = null,
    @SerialName("soc_temp_c") val socTempC: Float? = null,
    @SerialName("paused_thermalcore") val pausedThermalcore: Boolean = false,
    @SerialName("active_zone_count") val activeZoneCount: Int = 0,
    @SerialName("spoofed_mount_count") val spoofedMountCount: Int = 0,
    @SerialName("stopped_service_count") val stoppedServiceCount: Int = 0
)

@Serializable
data class ThermalCapabilities(
    val vendor: String = "generic",
    @SerialName("has_qualcomm") val hasQualcomm: Boolean = false,
    @SerialName("has_mediatek") val hasMediatek: Boolean = false,
    @SerialName("has_xiaomi") val hasXiaomi: Boolean = false,
    @SerialName("has_battery_sensor") val hasBatterySensor: Boolean = false,
    @SerialName("controllable_zone_count") val controllableZoneCount: Int = 0,
    @SerialName("protected_zone_count") val protectedZoneCount: Int = 0,
    @SerialName("available_policies") val availablePolicies: List<String> = emptyList(),
    @SerialName("has_thermal_services") val hasThermalServices: Boolean = false,
    @SerialName("has_kernel_panic_nodes") val hasKernelPanicNodes: Boolean = false,
    @SerialName("spoof_supported") val spoofSupported: Boolean = false
)

@Serializable
data class ThermalCutoffEvent(
    @SerialName("timestamp_ms") val timestampMs: Long = 0L,
    @SerialName("battery_temp_c") val batteryTempC: Float = 0f,
    @SerialName("threshold_c") val thresholdC: Int = 46,
    @SerialName("previous_mode") val previousMode: String = "off",
    @SerialName("active_package") val activePackage: String? = null
)

@Serializable
data class ThermalStatus(
    @SerialName("experimental_enabled") val experimentalEnabled: Boolean = false,
    val config: ThermalKillerConfig = ThermalKillerConfig(),
    val runtime: ThermalRuntimeStatus = ThermalRuntimeStatus(),
    val capabilities: ThermalCapabilities = ThermalCapabilities(),
    @SerialName("cutoff_history") val cutoffHistory: List<ThermalCutoffEvent> = emptyList()
)

@Serializable
data class ZygiskStatus(
    val detected: Boolean = false,
    val provider: String = "none",
    @SerialName("module_installed") val moduleInstalled: Boolean = false,
    @SerialName("module_loaded") val moduleLoaded: Boolean = false,
    @SerialName("reboot_required") val rebootRequired: Boolean = false
)

@Serializable
data class SpoofDeviceProfile(
    val name: String = "",
    val manufacturer: String = "",
    val brand: String = "",
    val model: String = "",
    val device: String = "",
    val product: String = "",
    val hardware: String = "",
    val board: String = "",
    val fingerprint: String = "",
    val id: String = "",
    @SerialName("soc_model") val socModel: String = "",
    @SerialName("soc_manufacturer") val socManufacturer: String = ""
)

@Serializable
data class SpoofPreset(
    val id: String = "",
    @SerialName("display_name") val displayName: String = "",
    @SerialName("short_name") val shortName: String = "",
    val manufacturer: String = "",
    val brand: String = "",
    val model: String = "",
    val device: String = "",
    val product: String = "",
    val hardware: String = "",
    val board: String = "",
    val fingerprint: String = "",
    @SerialName("id_prop") val idProp: String = "",
    @SerialName("soc_model") val socModel: String = "",
    @SerialName("soc_manufacturer") val socManufacturer: String = ""
)

@Serializable
data class SpoofPackageAssignment(
    val preset: String = "",
    val custom: SpoofDeviceProfile? = null
)

@Serializable
data class SpoofStatus(
    @SerialName("experimental_enabled") val experimentalEnabled: Boolean = false,
    val zygisk: ZygiskStatus = ZygiskStatus(),
    @SerialName("active_count") val activeCount: Int = 0,
    val packages: Map<String, SpoofPackageAssignment> = emptyMap(),
    val presets: List<SpoofPreset> = emptyList()
)

@Serializable
data class SpoofForceStopResponse(
    @SerialName("package") val packageName: String = "",
    val stopped: Boolean = false
)

@Serializable
data class SpoofImportResponse(
    @SerialName("imported_count") val importedCount: Int = 0,
    @SerialName("imported_packages") val importedPackages: List<String> = emptyList(),
    val status: SpoofStatus = SpoofStatus()
)

@Serializable
data class DiagnosticsDaemonEntry(
    val name: String = "",
    val running: Boolean = false,
    val pids: List<Int> = emptyList(),
    val enabled: Boolean? = null
)

@Serializable
data class DiagnosticsBinderIpc(
    @SerialName("daemon_registered") val daemonRegistered: Boolean = false,
    @SerialName("sysdaemon_registered") val sysdaemonRegistered: Boolean = false
)

@Serializable
data class DiagnosticsDaemons(
    val service: DiagnosticsDaemonEntry = DiagnosticsDaemonEntry(name = "darkniusx-service"),
    val appmonitoring: DiagnosticsDaemonEntry = DiagnosticsDaemonEntry(name = "darkniusx-appmonitoring"),
    val thermalcore: DiagnosticsDaemonEntry = DiagnosticsDaemonEntry(name = "thermalcore"),
    @SerialName("binder_ipc") val binderIpc: DiagnosticsBinderIpc = DiagnosticsBinderIpc()
)

@Serializable
data class DiagnosticsConflicts(
    @SerialName("module_installed") val moduleInstalled: Boolean = false,
    @SerialName("azenith_installed") val azenithInstalled: Boolean = false,
    @SerialName("azenith_active") val azenithActive: Boolean = false,
    @SerialName("optimizer_installed") val optimizerInstalled: Boolean = false,
    @SerialName("optimizer_active") val optimizerActive: Boolean = false
)

@Serializable
data class DiagnosticsSpoof(
    @SerialName("experimental_enabled") val experimentalEnabled: Boolean = false,
    @SerialName("spoofed_app_count") val spoofedAppCount: Int = 0,
    val zygisk: ZygiskStatus = ZygiskStatus()
)

@Serializable
data class DiagnosticsProtectedZone(
    val name: String = "",
    @SerialName("zone_type") val zoneType: String = "",
    @SerialName("temp_c") val tempC: Float? = null
)

@Serializable
data class DiagnosticsThermalSafety(
    @SerialName("experimental_enabled") val experimentalEnabled: Boolean = false,
    val mode: String = "off",
    val engaged: Boolean = false,
    @SerialName("safety_enabled") val safetyEnabled: Boolean = true,
    @SerialName("safety_temp_c") val safetyTempC: Int = 46,
    @SerialName("safety_tripped") val safetyTripped: Boolean = false,
    @SerialName("battery_temp_c") val batteryTempC: Float? = null,
    @SerialName("cutoff_event_count") val cutoffEventCount: Int = 0,
    @SerialName("controllable_zone_count") val controllableZoneCount: Int = 0,
    @SerialName("protected_zones") val protectedZones: List<DiagnosticsProtectedZone> = emptyList()
)

@Serializable
data class DiagnosticsConfigFile(
    val name: String = "",
    val exists: Boolean = false,
    @SerialName("valid_json") val validJson: Boolean = true
)

@Serializable
data class DiagnosticsConfigs(
    @SerialName("total_checked") val totalChecked: Int = 0,
    @SerialName("present_count") val presentCount: Int = 0,
    @SerialName("corrupt_count") val corruptCount: Int = 0,
    val files: List<DiagnosticsConfigFile> = emptyList()
)

@Serializable
data class DiagnosticsReport(
    @SerialName("overall_status") val overallStatus: String = "healthy",
    val warnings: List<String> = emptyList(),
    val daemons: DiagnosticsDaemons = DiagnosticsDaemons(),
    val conflicts: DiagnosticsConflicts = DiagnosticsConflicts(),
    val spoof: DiagnosticsSpoof = DiagnosticsSpoof(),
    @SerialName("thermal_safety") val thermalSafety: DiagnosticsThermalSafety = DiagnosticsThermalSafety(),
    val configs: DiagnosticsConfigs = DiagnosticsConfigs()
)

data class InstalledAppMeta(
    val packageName: String,
    val label: String,
    val isSystem: Boolean,
    val isGame: Boolean,
    val uid: Int
)

object DarkniusToolsRepository {
    const val MANAGER_PACKAGE = "zr.darkniusx"
    private const val DAEMON_BIN = "/data/adb/modules/DarkniusX/system/bin/darkniusx-service"
    private const val ANDROID_USER_STRIDE = 100_000
    private const val FIRST_APP_UID = 10_000
    private const val MAX_PACKAGE_LEN = 255

    val CRITICAL_SYSTEM_PACKAGES: Set<String> = setOf(
        "zr.darkniusx",
        "android",
        "com.android.systemui",
        "com.android.providers.settings"
    )

    val SPOOF_PROTECTED_PACKAGES: Set<String> = setOf(
        "zr.darkniusx",
        "android",
        "system",
        "com.android.systemui",
        "com.android.vending",
        "com.google.android.gms",
        "com.google.android.gsf",
        "com.android.providers.settings",
        "com.topjohnwu.magisk",
        "me.weishu.kernelsu",
        "com.rifsxd.ksunext",
        "me.bmax.apatch"
    )

    fun isSpoofProtectedUid(uid: Int?): Boolean {
        if (uid == null || uid < 0) return false
        return (uid % ANDROID_USER_STRIDE) < FIRST_APP_UID
    }

    fun isSpoofProtected(app: InstalledAppMeta): Boolean {
        if (SPOOF_PROTECTED_PACKAGES.contains(app.packageName.lowercase(Locale.US))) return true
        return isSpoofProtectedUid(app.uid)
    }

    fun isSpoofProtectedPackage(pkg: String, uid: Int? = null): Boolean {
        if (SPOOF_PROTECTED_PACKAGES.contains(pkg.trim().lowercase(Locale.US))) return true
        return isSpoofProtectedUid(uid)
    }

    fun formatZygiskProviderName(provider: String): String = when (provider.lowercase(Locale.US)) {
        "zygisknext" -> "ZygiskNext"
        "rezygisk" -> "ReZygisk"
        "magisk" -> "Magisk Zygisk"
        else -> provider
    }

    private val dottedPackageRegex = Regex("^[A-Za-z0-9_]+(\\.[A-Za-z0-9_]+)+$")
    private val lodPackageRegex = Regex("^[A-Za-z0-9_.]+$")
    private val thermalPolicyRegex = Regex("^[a-z0-9_-]{1,32}$")

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        coerceInputValues = true
        encodeDefaults = true
    }

    fun isBuiltInFlushProtected(app: InstalledAppMeta): Boolean {
        if (app.packageName == MANAGER_PACKAGE) return true
        return (app.uid % ANDROID_USER_STRIDE) < FIRST_APP_UID
    }

    fun isBuiltInFocusProtected(app: InstalledAppMeta): Boolean {
        if (app.isSystem) return true
        if (app.packageName == MANAGER_PACKAGE) return true
        if (SPOOF_PROTECTED_PACKAGES.contains(app.packageName.lowercase(Locale.US))) return true
        return (app.uid % ANDROID_USER_STRIDE) < FIRST_APP_UID
    }

    fun isValidDottedPackage(pkg: String): Boolean {
        val trimmed = pkg.trim()
        return trimmed.isNotEmpty() &&
            trimmed.length <= MAX_PACKAGE_LEN &&
            dottedPackageRegex.matches(trimmed)
    }

    fun isValidLodPackage(pkg: String): Boolean {
        val trimmed = pkg.trim()
        return trimmed.isNotEmpty() &&
            trimmed.length <= MAX_PACKAGE_LEN &&
            lodPackageRegex.matches(trimmed)
    }

    fun formatBytes(bytes: Long): String {
        if (bytes <= 0L) return "0 B"
        val units = arrayOf("B", "KB", "MB", "GB", "TB")
        var value = bytes.toDouble()
        var index = 0
        while (value >= 1024.0 && index < units.lastIndex) {
            value /= 1024.0
            index++
        }
        return if (index == 0) {
            String.format(Locale.US, "%d %s", bytes, units[0])
        } else {
            String.format(Locale.US, "%.1f %s", value, units[index])
        }
    }

    private fun escapeShellArg(value: String): String {
        return "'" + value.replace("'", "'\\''") + "'"
    }

    private fun buildCommand(args: List<String>): String {
        val quotedArgs = args.joinToString(" ") { escapeShellArg(it) }
        val bin = escapeShellArg(DAEMON_BIN)
        return "if [ -x $bin ]; then $bin tool $quotedArgs; " +
            "elif command -v darkniusx-service >/dev/null 2>&1; then darkniusx-service tool $quotedArgs; " +
            "else echo '{\"ok\":false,\"data\":null,\"error\":\"DarkniusX daemon binary was not found. Reinstall or enable the DarkniusX module.\"}'; exit 127; fi"
    }

    private suspend fun <T> executeWithSerializer(
        args: List<String>,
        deserializer: DeserializationStrategy<T>
    ): Result<T> = withContext(Dispatchers.IO) {
        runCatching {
            if (!RootUtils.requestRootAccess()) {
                throw ToolCommandException("Root access is required to run DarkniusX tools.")
            }

            val cmdResult = Shell.cmd(buildCommand(args)).exec()
            val jsonLine = cmdResult.out.asReversed()
                .map { it.trim() }
                .firstOrNull { it.startsWith("{") && it.endsWith("}") }
                ?: cmdResult.err.asReversed()
                    .map { it.trim() }
                    .firstOrNull { it.startsWith("{") && it.endsWith("}") }

            if (jsonLine == null) {
                val diagnostic = (cmdResult.err.ifEmpty { cmdResult.out })
                    .joinToString(" ")
                    .trim()
                    .take(160)
                val suffix = if (diagnostic.isNotBlank()) " ($diagnostic)" else ""
                throw ToolCommandException("No JSON response from darkniusx-service (exit ${cmdResult.code})$suffix.")
            }

            val envelope = json.decodeFromString<ToolEnvelope>(jsonLine)
            if (!envelope.ok) {
                throw ToolCommandException(
                    envelope.error?.takeIf { it.isNotBlank() }
                        ?: "Daemon rejected the tool request."
                )
            }

            val payload = envelope.data
                ?: throw ToolCommandException("Daemon returned an empty payload.")
            json.decodeFromJsonElement(deserializer, payload)
        }
    }

    private suspend inline fun <reified T> executeTool(args: List<String>): Result<T> =
        executeWithSerializer(args, serializer())

    suspend fun lodStatus(): Result<LodStatus> = executeTool(listOf("lod", "status"))

    suspend fun lodSetLevel(level: Int): Result<LodStatus> {
        if (level !in 0..4) {
            return Result.failure(ToolCommandException("LOD level must be between 0 and 4."))
        }
        return executeTool(listOf("lod", "set-level", level.toString()))
    }

    suspend fun lodSetScope(scope: String): Result<LodStatus> {
        if (scope != "global" && scope != "selected") {
            return Result.failure(ToolCommandException("LOD scope must be global or selected."))
        }
        return executeTool(listOf("lod", "set-scope", scope))
    }

    suspend fun lodTogglePackage(pkg: String): Result<LodStatus> {
        val cleanPkg = pkg.trim()
        if (!isValidLodPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("lod", "toggle-pkg", cleanPkg))
    }

    suspend fun lodApply(): Result<LodStatus> = executeTool(listOf("lod", "apply"))

    suspend fun flushStatus(): Result<FlushStatus> = executeTool(listOf("flush", "status"))

    suspend fun flushRun(mode: String): Result<FlushResult> {
        if (mode != "safe" && mode != "aggressive" && mode != "extreme") {
            return Result.failure(ToolCommandException("Flush mode must be safe, aggressive, or extreme."))
        }
        return executeTool(listOf("flush", "run", mode))
    }

    suspend fun flushWhitelistList(): Result<FlushWhitelistListResponse> =
        executeTool(listOf("flush", "whitelist-list"))

    suspend fun flushWhitelistToggle(pkg: String): Result<FlushWhitelistToggleResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("flush", "whitelist-toggle", cleanPkg))
    }

    suspend fun focusStatus(): Result<FocusStatus> = executeTool(listOf("focus", "status"))

    suspend fun focusSetMode(mode: String): Result<FocusStatus> {
        val cleanMode = mode.trim().lowercase(Locale.US)
        if (cleanMode != "off" && cleanMode != "auto" && cleanMode != "manual") {
            return Result.failure(ToolCommandException("Focus mode must be off, auto, or manual."))
        }
        return executeTool(listOf("focus", "set-mode", cleanMode))
    }

    suspend fun focusSetStrict(strict: Boolean): Result<FocusStatus> =
        executeTool(listOf("focus", "set-strict", if (strict) "true" else "false"))

    suspend fun focusWhitelistToggle(pkg: String): Result<FocusWhitelistToggleResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("focus", "whitelist-toggle", cleanPkg))
    }

    suspend fun focusApply(activeGamePkg: String? = null): Result<FocusStatus> {
        val cleanPkg = activeGamePkg?.trim()?.takeIf { isValidDottedPackage(it) }
        val args = if (cleanPkg != null) listOf("focus", "apply", cleanPkg) else listOf("focus", "apply")
        return executeTool(args)
    }

    suspend fun focusRestore(): Result<FocusStatus> =
        executeTool(listOf("focus", "restore"))

    suspend fun cleanerStatus(): Result<CleanerStatus> = executeTool(listOf("cleaner", "status"))

    suspend fun cleanerRun(): Result<CleanerLastRun> = executeTool(listOf("cleaner", "run"))

    suspend fun cleanerSetSchedule(minutes: Long): Result<CleanerStatus> {
        if (minutes < 0L || minutes > 43_200L) {
            return Result.failure(ToolCommandException("Schedule interval must be between 0 and 43200 minutes."))
        }
        return executeTool(listOf("cleaner", "set-schedule", minutes.toString()))
    }

    suspend fun cleanerExcludeToggle(pkg: String): Result<CleanerStatus> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("cleaner", "exclude-toggle", cleanPkg))
    }

    suspend fun fstrimStatus(): Result<FstrimStatus> = executeTool(listOf("fstrim", "status"))

    suspend fun fstrimRun(): Result<FstrimLastRun> = executeTool(listOf("fstrim", "run"))

    suspend fun dozeStatus(): Result<DozeStatus> = executeTool(listOf("doze", "status"))

    suspend fun dozeSetGms(enabled: Boolean): Result<DozeStatus> =
        executeTool(listOf("doze", "set-gms", if (enabled) "true" else "false"))

    suspend fun dozeSetDeepSleep(enabled: Boolean, delaySecs: Long? = null): Result<DozeStatus> {
        val args = mutableListOf("doze", "set-deep-sleep", if (enabled) "true" else "false")
        if (delaySecs != null) {
            if (delaySecs !in 10L..3600L) {
                return Result.failure(ToolCommandException("Screen-off delay must be between 10 and 3600 seconds."))
            }
            args.add(delaySecs.toString())
        }
        return executeTool(args)
    }

    suspend fun dozeReplayOverlay(): Result<DozeStatus> = executeTool(listOf("doze", "replay-overlay"))

    suspend fun appsUsers(): Result<UsersListResponse> = executeTool(listOf("apps", "users"))

    suspend fun appsList(userId: Int): Result<AppsListResponse> =
        executeTool(listOf("apps", "list", userId.coerceAtLeast(0).toString()))

    suspend fun appsFreeze(userId: Int, pkg: String): Result<FreezeResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("apps", "freeze", userId.coerceAtLeast(0).toString(), cleanPkg))
    }

    suspend fun appsUnfreeze(userId: Int, pkg: String): Result<FreezeResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("apps", "unfreeze", userId.coerceAtLeast(0).toString(), cleanPkg))
    }

    suspend fun appsDebloat(userId: Int, pkg: String): Result<DebloatResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("apps", "debloat", userId.coerceAtLeast(0).toString(), cleanPkg))
    }

    suspend fun appsRestore(userId: Int, pkg: String): Result<RestoreResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("apps", "restore", userId.coerceAtLeast(0).toString(), cleanPkg))
    }

    suspend fun experimentalStatus(): Result<ExperimentalStatus> =
        executeTool(listOf("experimental", "status"))

    suspend fun experimentalSet(flag: String, enabled: Boolean): Result<ExperimentalStatus> =
        executeTool(listOf("experimental", "set", flag.trim(), if (enabled) "true" else "false"))

    suspend fun spoofStatus(): Result<SpoofStatus> =
        executeTool(listOf("spoof", "status"))

    suspend fun spoofSetPackage(pkg: String, presetId: String): Result<SpoofStatus> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        if (isSpoofProtectedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Package $cleanPkg is protected."))
        }
        return executeTool(listOf("spoof", "set-pkg", cleanPkg, presetId.trim()))
    }

    suspend fun spoofSetCustom(pkg: String, profile: SpoofDeviceProfile): Result<SpoofStatus> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        if (isSpoofProtectedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Package $cleanPkg is protected."))
        }
        val encoded = json.encodeToString(SpoofDeviceProfile.serializer(), profile)
        return executeTool(listOf("spoof", "set-custom", cleanPkg, encoded))
    }

    suspend fun spoofClearPackage(pkg: String): Result<SpoofStatus> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        return executeTool(listOf("spoof", "clear-pkg", cleanPkg))
    }

    suspend fun spoofForceStop(pkg: String): Result<SpoofForceStopResponse> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        if (isSpoofProtectedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Package $cleanPkg is protected."))
        }
        return executeTool(listOf("spoof", "force-stop", cleanPkg))
    }

    suspend fun spoofExport(pkg: String? = null): Result<String> {
        val args = mutableListOf("spoof", "export")
        if (!pkg.isNullOrBlank()) {
            val cleanPkg = pkg.trim()
            if (!isValidDottedPackage(cleanPkg)) {
                return Result.failure(ToolCommandException("Invalid package name: $pkg"))
            }
            if (isSpoofProtectedPackage(cleanPkg)) {
                return Result.failure(ToolCommandException("Package $cleanPkg is protected."))
            }
            args.add(cleanPkg)
        }
        val prettyJson = Json { prettyPrint = true }
        return executeWithSerializer(args, JsonElement.serializer()).map { element ->
            prettyJson.encodeToString(JsonElement.serializer(), element) + "\n"
        }
    }

    suspend fun spoofImport(rawJson: String): Result<SpoofImportResponse> {
        val trimmed = rawJson.trim()
        if (trimmed.isEmpty()) {
            return Result.failure(ToolCommandException("Spoof profile file is empty."))
        }
        return executeTool(listOf("spoof", "import", trimmed))
    }

    private fun validateThermalPackage(pkg: String): Result<String> {
        val cleanPkg = pkg.trim()
        if (!isValidDottedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Invalid package name: $pkg"))
        }
        if (isSpoofProtectedPackage(cleanPkg)) {
            return Result.failure(ToolCommandException("Package $cleanPkg is protected."))
        }
        return Result.success(cleanPkg)
    }

    suspend fun thermalStatus(): Result<ThermalStatus> =
        executeTool(listOf("thermal", "status"))

    suspend fun thermalSetMode(mode: String): Result<ThermalStatus> {
        val cleanMode = mode.trim().lowercase(Locale.US)
        if (cleanMode != "off" && cleanMode != "auto" && cleanMode != "static") {
            return Result.failure(ToolCommandException("Thermal mode must be off, auto, or static."))
        }
        return executeTool(listOf("thermal", "set-mode", cleanMode))
    }

    suspend fun thermalSetZoneAction(action: String, spoofTempC: Int? = null): Result<ThermalStatus> {
        val cleanAction = action.trim().lowercase(Locale.US)
        if (cleanAction != "off" && cleanAction != "disable" && cleanAction != "spoof") {
            return Result.failure(ToolCommandException("Zone action must be off, disable, or spoof."))
        }
        val args = mutableListOf("thermal", "set-zone-action", cleanAction)
        if (spoofTempC != null) {
            if (spoofTempC !in 20..40) {
                return Result.failure(ToolCommandException("Spoof temperature must be between 20 and 40 °C."))
            }
            args.add(spoofTempC.toString())
        }
        return executeTool(args)
    }

    suspend fun thermalSetStopServices(enabled: Boolean): Result<ThermalStatus> =
        executeTool(listOf("thermal", "set-stop-services", if (enabled) "true" else "false"))

    suspend fun thermalSetSocUnlock(enabled: Boolean): Result<ThermalStatus> =
        executeTool(listOf("thermal", "set-soc-unlock", if (enabled) "true" else "false"))

    suspend fun thermalSetPolicy(policy: String): Result<ThermalStatus> {
        val cleanPolicy = policy.trim()
        if (!thermalPolicyRegex.matches(cleanPolicy)) {
            return Result.failure(
                ToolCommandException("Invalid thermal policy '$policy': expected [a-z0-9_-] (1..32 chars).")
            )
        }
        return executeTool(listOf("thermal", "set-policy", cleanPolicy))
    }

    suspend fun thermalSetKernelPanic(enabled: Boolean): Result<ThermalStatus> =
        executeTool(listOf("thermal", "set-kernel-panic", if (enabled) "true" else "false"))

    suspend fun thermalSetSafety(enabled: Boolean, tempC: Int? = null): Result<ThermalStatus> {
        val args = mutableListOf("thermal", "set-safety", if (enabled) "true" else "false")
        if (tempC != null) {
            if (tempC !in 40..55) {
                return Result.failure(ToolCommandException("Safety temperature must be between 40 and 55 °C."))
            }
            args.add(tempC.toString())
        }
        return executeTool(args)
    }

    suspend fun thermalTogglePackage(pkg: String): Result<ThermalStatus> {
        val cleanPkg = validateThermalPackage(pkg).getOrElse { return Result.failure(it) }
        return executeTool(listOf("thermal", "toggle-pkg", cleanPkg))
    }

    suspend fun thermalSetPackage(pkg: String, enabled: Boolean): Result<ThermalStatus> {
        val cleanPkg = validateThermalPackage(pkg).getOrElse { return Result.failure(it) }
        return executeTool(listOf("thermal", "set-pkg", cleanPkg, if (enabled) "true" else "false"))
    }

    suspend fun thermalRestore(): Result<ThermalStatus> =
        executeTool(listOf("thermal", "restore"))

    suspend fun thermalClearHistory(): Result<ThermalStatus> =
        executeTool(listOf("thermal", "clear-history"))

    suspend fun diagnosticsStatus(): Result<DiagnosticsReport> =
        executeTool(listOf("diagnostics", "status"))

    suspend fun loadInstalledApps(context: Context): List<InstalledAppMeta> =
        withContext(Dispatchers.IO) {
            val pm = context.packageManager
            val installed = runCatching {
                pm.getInstalledPackages(PackageManager.GET_META_DATA)
            }.getOrDefault(emptyList())

            installed.mapNotNull { pkgInfo ->
                val appInfo = pkgInfo.applicationInfo ?: return@mapNotNull null
                val label = runCatching {
                    appInfo.loadLabel(pm).toString()
                }.getOrDefault(pkgInfo.packageName).ifBlank { pkgInfo.packageName }
                val isSystem = (appInfo.flags and ApplicationInfo.FLAG_SYSTEM) != 0 ||
                    (appInfo.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) != 0
                @Suppress("DEPRECATION")
                val isGame = appInfo.category == ApplicationInfo.CATEGORY_GAME ||
                    (appInfo.flags and ApplicationInfo.FLAG_IS_GAME) != 0
                InstalledAppMeta(
                    packageName = pkgInfo.packageName,
                    label = label,
                    isSystem = isSystem,
                    isGame = isGame,
                    uid = appInfo.uid
                )
            }.sortedBy { it.label.lowercase(Locale.getDefault()) }
        }

    suspend fun resolveArchiveLabels(
        context: Context,
        entries: List<AppPackageEntry>,
        knownLabels: Map<String, String>
    ): Map<String, String> = withContext(Dispatchers.IO) {
        val pm = context.packageManager
        val resolved = LinkedHashMap<String, String>()
        for (entry in entries) {
            if (knownLabels.containsKey(entry.packageName)) continue
            val apkPath = entry.apkPath?.takeIf { it.isNotBlank() } ?: continue
            val label = runCatching {
                @Suppress("DEPRECATION")
                val pkgInfo = pm.getPackageArchiveInfo(apkPath, 0) ?: return@runCatching null
                val appInfo = pkgInfo.applicationInfo ?: return@runCatching null
                appInfo.packageName = entry.packageName
                appInfo.sourceDir = apkPath
                appInfo.publicSourceDir = apkPath
                appInfo.loadLabel(pm).toString().trim().takeIf { it.isNotEmpty() }
            }.getOrNull()
            if (!label.isNullOrBlank()) {
                resolved[entry.packageName] = label
            }
        }
        resolved
    }
}
