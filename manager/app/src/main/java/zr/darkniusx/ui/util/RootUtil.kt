/*
 * Copyright (C) 2026-2027 Zexshia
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

package zr.darkniusx.ui.util


import com.topjohnwu.superuser.Shell
import com.topjohnwu.superuser.io.SuFile
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.shareIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.delay
import zr.darkniusx.R


object RootUtils {
    private const val MODULE_DIR = "/data/adb/modules/DarkniusX"
    private const val API_DIR_PATH = "/data/data/zr.darkniusx/API"
    private const val PROFILE_FILE_NAME = "current_profile"
    private const val PROFILE_PATH = "$API_DIR_PATH/$PROFILE_FILE_NAME"
    private const val DAEMON_API_DIR_PATH = "/data/adb/.config/DarkniusX/API"
    private const val DAEMON_PROFILE_PATH = "$DAEMON_API_DIR_PATH/$PROFILE_FILE_NAME"
    private const val MODES_FILE_NAME = "current_modes"
    private const val MODES_PATH = "$API_DIR_PATH/$MODES_FILE_NAME"
    private const val DAEMON_MODES_PATH = "$DAEMON_API_DIR_PATH/$MODES_FILE_NAME"

    internal fun readRootFile(path: String): String? {
        return try {
            val file = SuFile(path)
            if (!file.exists()) return null
            file.newInputStream().bufferedReader().use { it.readText().trim() }
        } catch (e: Exception) {
            null
        }
    }

    /** App-private mirror files can be read directly; only fall back to root. */
    private fun readDirectOrRoot(path: String): String? {
        val direct = try {
            File(path).takeIf { it.exists() }?.readText()?.trim()
        } catch (_: Exception) {
            null
        }
        return direct ?: readRootFile(path)
    }

    /** Shared poller for daemon API files so multiple collectors do not multiply root SuFile forks. */
    private val watcherScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val daemonFileEvents: SharedFlow<String> = flow {
        var lastProfile: String? = null
        var lastModes: String? = null
        while (true) {
            val profile = (readMirror()?.trim()?.takeIf { it.isNotEmpty() }
                ?: readRootFile(DAEMON_PROFILE_PATH)?.trim())
            if (profile != null && profile != lastProfile) {
                lastProfile = profile
                emit(PROFILE_FILE_NAME)
            }
            val modes = (try {
                File(MODES_PATH).takeIf { it.exists() }?.readText()?.trim()?.takeIf { it.isNotEmpty() }
            } catch (_: Exception) {
                null
            } ?: readRootFile(DAEMON_MODES_PATH)?.trim())
            if (modes != null && modes != lastModes) {
                lastModes = modes
                emit(MODES_FILE_NAME)
            }
            delay(600)
        }
    }.shareIn(watcherScope, SharingStarted.WhileSubscribed(5_000), replay = 0)

    /** One `pidof` poll shared by all liveness collectors. */
    private val serviceStatusEvents: SharedFlow<Pair<Int, String>> = flow {
        var last: Pair<Int, String>? = null
        while (true) {
            val current = getServiceStatusRes()
            if (current != last) {
                emit(current)
                last = current
            }
            delay(2_000)
        }
    }.shareIn(watcherScope, SharingStarted.WhileSubscribed(5_000), replay = 1)

    /** Writes [content] atomically via root; writes verbatim without adding a trailing newline. */
    internal fun writeRootFile(path: String, content: String) {
        try {
            val file = SuFile(path)
            val dir = SuFile(path.substringBeforeLast('/', ""))
            if (!dir.exists()) dir.mkdirs()
            val tmp = SuFile(dir, file.name + ".tmp_" + System.nanoTime())
            tmp.newOutputStream().use { it.write(content.toByteArray()) }
            tmp.renameTo(file)
        } catch (e: Exception) {
            // no-op
        }
    }

    internal fun touchRootFile(path: String) {
        try {
            val file = SuFile(path)
            if (!file.exists()) {
                SuFile(path.substringBeforeLast('/', "")).mkdirs()
                file.createNewFile()
            }
        } catch (e: Exception) {
            // no-op
        }
    }

    internal fun rootFileExists(path: String): Boolean {
        return try {
            SuFile(path).exists()
        } catch (e: Exception) {
            false
        }
    }

    internal fun deleteRootFile(path: String) {
        try {
            SuFile(path).delete()
        } catch (e: Exception) {
            // no-op
        }
    }

    private fun syncProfileState() {
        val apiDir = SuFile(API_DIR_PATH)
        if (!apiDir.exists()) {
            apiDir.mkdirs()
        }

        val daemonFile = SuFile(DAEMON_PROFILE_PATH)
        if (daemonFile.exists()) {
            val content = daemonFile.newInputStream().bufferedReader().use { it.readText() }
            // Skip writing unchanged values to avoid re-triggering the directory observer in a loop.
            if (content == readMirror()) return
            writeRootFile(PROFILE_PATH, content)
        }
    }

    private fun readMirror(): String? = try {
        File(PROFILE_PATH).takeIf { it.exists() }?.readText()
    } catch (e: Exception) {
        null
    }

    fun getModuleVersionCode(): Int {
        val content = readRootFile("$MODULE_DIR/module.prop")
            ?: return -1
        val line = content.lineSequence()
            .firstOrNull { it.startsWith("versionCode=") }
            ?: return -1
        return line.substringAfter("versionCode=").trim().toIntOrNull() ?: -1
    }

    data class GameInfo(val pkg: String?, val startTime: String?)

    fun observeGameInfo(): Flow<GameInfo> = flow {
        var lastInfo: GameInfo? = null
        while (true) {
            val raw = readDirectOrRoot("/data/data/zr.darkniusx/API/gameinfo")
            var currentInfo = GameInfo(null, null)

            if (!raw.isNullOrBlank()) {
                val lines = raw.lines()
                val firstLine = lines[0].split(" ")

                val pkg = firstLine.getOrNull(0)?.takeIf { it != "NULL" && it.isNotBlank() }
                val time = lines.find { it.startsWith("Time:") }?.substringAfter("Time:")?.trim()

                currentInfo = GameInfo(pkg, time)
            }

            if (currentInfo != lastInfo) {
                emit(currentInfo)
                lastInfo = currentInfo
            }
            delay(2000)
        }
    }.flowOn(Dispatchers.IO)

    // Exposes raw "0".."3" because "1" maps to two labels under litemode and dialogs cannot match by label.
    fun observeProfileValue(): Flow<String> = callbackFlow {
        syncProfileState()

        trySend(getCurrentProfileValue())

        val job = launch {
            daemonFileEvents.collect { file ->
                if (file == PROFILE_FILE_NAME) {
                    syncProfileState()
                    trySend(getCurrentProfileValue())
                }
            }
        }

        awaitClose { job.cancel() }
    }.flowOn(Dispatchers.IO)

    /** Watches the `current_modes` mirror so auto-mode flips from Settings or the QS tile propagate immediately. */
    fun observeAutoMode(): Flow<String> = callbackFlow {
        trySend(getAutoModeValue())

        val job = launch {
            daemonFileEvents.collect { file ->
                if (file == MODES_FILE_NAME) trySend(getAutoModeValue())
            }
        }

        awaitClose { job.cancel() }
    }.flowOn(Dispatchers.IO)

    private fun getAutoModeValue(): String =
        try {
            File(MODES_PATH).takeIf { it.exists() }?.readText()?.trim()?.takeIf { it.isNotEmpty() }
        } catch (_: Exception) {
            null
        } ?: readRootFile(DAEMON_MODES_PATH)?.trim()
            ?: if (ConfigUtils.load().autoMode) "1" else "0"

    fun getCurrentProfileValue(): String {
        // Prefer direct read of the app mirror to avoid a root SuFile shell on every profile event.
        val appMirror = readMirror()?.trim()
        if (!appMirror.isNullOrEmpty()) return appMirror
        return readRootFile(DAEMON_PROFILE_PATH)?.trim().orEmpty()
    }

    fun observeProfileRes(): Flow<Int> = callbackFlow {
        syncProfileState()

        trySend(getCurrentProfileRes())

        val job = launch {
            daemonFileEvents.collect { file ->
                if (file == PROFILE_FILE_NAME) {
                    syncProfileState()
                    trySend(getCurrentProfileRes())
                }
            }
        }

        awaitClose { job.cancel() }
    }.flowOn(Dispatchers.IO)

    fun getCurrentProfileRes(): Int {
        val content = readDirectOrRoot(PROFILE_PATH)?.trim()

        if (content.isNullOrBlank()) {
            return R.string.status_unknown
        }

        return when (content) {
            "0" -> R.string.status_initializing
            "1" -> {
                val isLite = PropertyUtils.get("sys.darkniusx.litemode", "0") == "1"
                if (isLite) R.string.profile_perflite else R.string.Profile_Performance
            }
            "2" -> R.string.Profile_Balanced
            "3" -> R.string.Profile_ECO_mode
            else -> R.string.status_unknown
        }
    }

    fun requestRootAccess(): Boolean {
        val currentShell = Shell.getCachedShell()
        if (currentShell != null && !currentShell.isRoot) {
            currentShell.close()
        }
        return Shell.getShell().isRoot
    }

    fun observeServiceStatusRes(): Flow<Pair<Int, String>> = serviceStatusEvents

    fun isRootGranted(): Boolean {
        val currentShell = Shell.getCachedShell()
        if (currentShell != null && !currentShell.isRoot) {
            currentShell.close()
        }
        return Shell.getShell().isRoot
    }

    fun getRootManager(): String {
        return try {
            val suVer = Shell.cmd("su -v").exec().out.firstOrNull() ?: ""
            when {
                suVer.contains("KernelSU", ignoreCase = true) -> "KernelSU"
                suVer.contains("MAGISK", ignoreCase = true) -> "Magisk"
                suVer.contains("APatch", ignoreCase = true) -> "APatch"
                SuFile("/data/adb/ksu").exists() -> "KernelSU"
                SuFile("/data/adb/magisk").exists() -> "Magisk"
                SuFile("/data/adb/ap").exists() -> "APatch"
                suVer.isNotBlank() -> suVer.substringAfter(':').ifBlank { suVer }
                else -> "Superuser"
            }
        } catch (_: Exception) {
            "Superuser"
        }
    }

    fun isModuleInstalled(): Boolean {
        return SuFile(MODULE_DIR).exists()
    }

    fun getServiceStatusRes(): Pair<Int, String> {
        // Keep `pidof`: libsu backs each SuFile read with a `dd` fork, making /proc scans far costlier.
        val result = Shell.cmd("pidof darkniusx-service").exec()
        return if (result.isSuccess) {
            val pid = result.out.firstOrNull() ?: ""
            R.string.status_alive to pid
        } else {
            R.string.status_suspended to ""
        }
    }

    fun isUpdateApkAvailable(): Boolean {
        return SuFile("/data/adb/modules/DarkniusX/DarkniusX.apk").exists()
    }

    fun isModuleUpdatePendingReboot(): Boolean {
        return SuFile("/data/adb/modules/DarkniusX/update").exists()
    }

    /**
     * Re-asserts all vendor package-visibility app-ops after boot, since MIUI/HyperOS ignore `pm grant` alone.
     * Also restores `SYSTEM_ALERT_WINDOW`, which those ROMs can reset and break Game Space overlay/service launch.
     */
    fun ensurePackageVisibility() {
        val cmds = mutableListOf(
            "appops set zr.darkniusx SYSTEM_ALERT_WINDOW allow",
            "pm grant zr.darkniusx android.permission.QUERY_ALL_PACKAGES",
            "pm grant zr.darkniusx com.android.permission.GET_INSTALLED_APPS",
            "appops set zr.darkniusx android:query_all_packages allow",
            "appops set zr.darkniusx query_all_packages allow",
            "appops set zr.darkniusx android:get_installed_apps allow",
            "appops set zr.darkniusx GET_INSTALLED_APPS allow",
            "appops set zr.darkniusx 10022 allow"
        )
        try {
            Shell.cmd(cmds.joinToString("\n") { "$it 2>/dev/null" }).exec()
        } catch (e: Exception) {
            // no-op
        }
    }
}
