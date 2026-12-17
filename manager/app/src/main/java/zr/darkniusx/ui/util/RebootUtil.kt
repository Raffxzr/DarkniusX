package zr.darkniusx.ui.util

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext

object RebootManager {
    private val lock = Any()
    private val dirtyKeys = mutableSetOf<String>()
    private val baselineValues = mutableMapOf<String, Boolean>()
    private val _pendingReboot = MutableStateFlow(false)
    val pendingReboot: StateFlow<Boolean> = _pendingReboot.asStateFlow()

    private const val FLAG_PATH = "/data/adb/modules/DarkniusX/reboot"
    private val persistentKeys = mutableSetOf<String>()
    private var persistentModuleFlag = false

    fun captureBaselineOnce(key: String, value: Boolean) = synchronized(lock) {
        baselineValues.putIfAbsent(key, value)
    }

    fun checkAgainstBaseline(key: String, value: Boolean) = synchronized(lock) {
        val base = baselineValues[key] ?: return@synchronized
        if (value != base) markDirtyLocked(key) else clearDirtyLocked(key)
    }

    fun wouldRequireReboot(key: String, value: Boolean): Boolean = synchronized(lock) {
        val base = baselineValues[key] ?: return@synchronized false
        value != base
    }

    private fun markDirtyLocked(key: String) {
        dirtyKeys.add(key)
        persistFlagLocked()
        recomputeLocked()
    }

    private fun clearDirtyLocked(key: String) {
        dirtyKeys.remove(key)
        persistFlagLocked()
        recomputeLocked()
    }

    private fun persistFlagLocked() {
        if (dirtyKeys.isNotEmpty() || persistentModuleFlag) {
            RootUtils.touchRootFile(FLAG_PATH)
        } else {
            RootUtils.deleteRootFile(FLAG_PATH)
        }
    }

    private fun recomputeLocked() {
        _pendingReboot.value = dirtyKeys.isNotEmpty() || persistentModuleFlag
    }

    suspend fun markRebootRequired(key: String) = withContext(Dispatchers.IO) {
        synchronized(lock) {
            persistentKeys.add(key)
            persistentModuleFlag = true
            persistFlagLocked()
            recomputeLocked()
        }
    }

    suspend fun refreshModuleFlag() = withContext(Dispatchers.IO) {
        val result = RootUtils.rootFileExists(FLAG_PATH)
        synchronized(lock) {
            if (!result) {
                persistentModuleFlag = false
                persistentKeys.clear()
            } else if (dirtyKeys.isEmpty()) {
                // Only promote an existing disk flag when no reversible tweak toggle wrote it.
                persistentModuleFlag = true
            }
            recomputeLocked()
        }
    }

    fun resetAll() = synchronized(lock) {
        dirtyKeys.clear()
        persistentKeys.clear()
        baselineValues.clear()
        persistentModuleFlag = false
        RootUtils.deleteRootFile(FLAG_PATH)
        recomputeLocked()
    }
}
