/*
 * Copyright (C) 2026-2027 Zexshia
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

package zr.darkniusx.ui.viewmodel


import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.graphics.drawable.Drawable
import android.os.Parcelable
import kotlinx.parcelize.IgnoredOnParcel
import android.os.SystemClock
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.topjohnwu.superuser.io.SuFile
import com.topjohnwu.superuser.io.SuFileInputStream
import java.text.Collator
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.parcelize.Parcelize
import kotlinx.serialization.json.Json
import org.json.JSONObject
import zr.darkniusx.R
import zr.darkniusx.ui.util.AppConfig
import java.io.File
import java.util.Locale as JavaLocale


class ApplistViewmodel : ViewModel() {

    companion object {
        private const val TAG = "ApplistViewmodel"

        // Minimum spinner visibility so fast package scans don't dismiss pull-to-refresh in one frame.
        private const val MIN_REFRESH_VISIBLE_MS = 1000L
        private val appsLock = Any()
        var apps by mutableStateOf<List<AppInfo>>(emptyList())

        @JvmStatic
        fun getAppIconDrawable(context: Context, packageName: String): Drawable? {
            val appList = synchronized(appsLock) { apps }
            val appDetail = appList.find { it.packageName == packageName }
            return appDetail?.packageInfo?.applicationInfo?.loadIcon(context.packageManager)
        }
    }

    @Parcelize
    data class AppInfo(
        val label: String,
        val packageInfo: PackageInfo,
        val isRecommended: Boolean = false,
        var isEnabledInConfig: Boolean = false,
        val overrideBadges: List<String> = emptyList()
    ) : Parcelable {
        val packageName: String get() = packageInfo.packageName
        val isSystem: Boolean get() = (packageInfo.applicationInfo?.flags?.and(ApplicationInfo.FLAG_SYSTEM) != 0)
        val uid: Int get() = packageInfo.applicationInfo?.uid ?: 0

        // Pre-lowercased for search filtering to avoid per-keystroke allocations.
        @IgnoredOnParcel
        internal val searchLabel: String = label.lowercase(Locale.getDefault())
        @IgnoredOnParcel
        internal val searchPackage: String = packageName.lowercase(Locale.getDefault())
    }

    var isRefreshing by mutableStateOf(false)

    enum class SystemFilter { SHOW_ALL, ONLY_SYSTEM, HIDE_SYSTEM }

    // Filter groups are AND-ed; filterEnabled/filterDisabled are OR-ed (neither or both = unrestricted).
    var systemFilter by mutableStateOf(SystemFilter.HIDE_SYSTEM)
    var filterGames by mutableStateOf(false)
    var filterEnabled by mutableStateOf(false)
    var filterDisabled by mutableStateOf(false)

    val activeFilterCount: Int
        get() = (if (filterGames) 1 else 0) +
                (if (filterEnabled) 1 else 0) +
                (if (filterDisabled) 1 else 0) +
                (if (systemFilter != SystemFilter.HIDE_SYSTEM) 1 else 0)

    fun resetFilters() {
        filterGames = false
        filterEnabled = false
        filterDisabled = false
        systemFilter = SystemFilter.HIDE_SYSTEM
    }
    
    var searchTextFieldValue by mutableStateOf(TextFieldValue(""))
        private set
    
    private val searchQueryString: String get() = searchTextFieldValue.text
    
    val searchQuery: String get() = searchTextFieldValue.text

    fun updateSearch(newValue: TextFieldValue) {
        searchTextFieldValue = newValue
    }
    
    fun clearSearch() {
        searchTextFieldValue = TextFieldValue("")
    }

    private val configPath = "/data/adb/.config/DarkniusX/gamelist/darkniusxApplist.json"
    private val mirrorPath = "/data/data/zr.darkniusx/API/darkniusxApplist.json"
    private val jsonHandler = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    // Shared by filteredApps and countIf so preview counts always match displayed results.
    private fun matchesFilters(
        app: AppInfo,
        query: String,
        games: Boolean,
        enabled: Boolean,
        disabled: Boolean,
        system: SystemFilter,
    ): Boolean {
        if (!(app.searchLabel.contains(query) || app.searchPackage.contains(query))) return false
        if (games && !app.isRecommended) return false
        val serviceOk = (!enabled && !disabled) ||
            (enabled && app.isEnabledInConfig) ||
            (disabled && !app.isEnabledInConfig)
        if (!serviceOk) return false
        return when (system) {
            SystemFilter.SHOW_ALL -> true
            SystemFilter.ONLY_SYSTEM -> app.isSystem
            SystemFilter.HIDE_SYSTEM -> !app.isSystem
        }
    }

    val filteredApps by derivedStateOf {
        val query = searchQueryString.lowercase(Locale.getDefault())
        synchronized(appsLock) {
            apps.filter {
                matchesFilters(it, query, filterGames, filterEnabled, filterDisabled, systemFilter)
            }.sortedWith(appComparator)
        }
    }

    /** What one option would show if turned on, holding every other group fixed. */
    fun countIf(
        games: Boolean = filterGames,
        enabled: Boolean = filterEnabled,
        disabled: Boolean = filterDisabled,
        system: SystemFilter = systemFilter,
    ): Int {
        val query = searchQueryString.lowercase(Locale.getDefault())
        return synchronized(appsLock) {
            apps.count { matchesFilters(it, query, games, enabled, disabled, system) }
        }
    }

    // Reuse one Collator instance to avoid per-comparison locale lookups and allocations.
    private val appComparator: Comparator<AppInfo> = run {
        val collator = Collator.getInstance(Locale.getDefault())
        compareByDescending<AppInfo> { it.isEnabledInConfig }
            .thenByDescending { it.isRecommended }
            .then(compareBy(collator) { it.label })
    }

    fun loadApps(context: Context, forceRefresh: Boolean = false) {
        if (!forceRefresh && apps.isNotEmpty()) return

        viewModelScope.launch(Dispatchers.IO) {
            isRefreshing = true
            val refreshStarted = SystemClock.elapsedRealtime()
            val pm = context.packageManager

            val appConfigs = getConfiguredApps()
            val (spoofExpEnabled, thermalExpEnabled) = readExperimentalFlags()
            val spoofBadges = if (spoofExpEnabled) getActiveSpoofBadges() else emptyMap()
            val thermalPackages = if (thermalExpEnabled) getActiveThermalPackages() else emptySet()
            val installed = pm.getInstalledPackages(PackageManager.GET_META_DATA)

            val loadedApps = installed.map { pkg ->
                val appInfo = pkg.applicationInfo
                

                @Suppress("DEPRECATION")
                val isGame = appInfo != null && (
                    appInfo.category == ApplicationInfo.CATEGORY_GAME ||
                    (appInfo.flags and ApplicationInfo.FLAG_IS_GAME) != 0
                )

                val appConfig = appConfigs[pkg.packageName]
                AppInfo(
                    label = appInfo?.loadLabel(pm)?.toString() ?: context.getString(R.string.status_unknown),
                    packageInfo = pkg,
                    isRecommended = isGame,
                    isEnabledInConfig = appConfig != null,
                    overrideBadges = appConfig?.let {
                        buildOverrideBadges(it, spoofBadges[pkg.packageName], pkg.packageName in thermalPackages)
                    }.orEmpty()
                )
            }

            withContext(Dispatchers.Main) {
                synchronized(appsLock) {
                    apps = loadedApps
                }
                val elapsed = SystemClock.elapsedRealtime() - refreshStarted
                val remaining = MIN_REFRESH_VISIBLE_MS - elapsed
                if (remaining > 0) delay(remaining)
                isRefreshing = false
            }
        }
    }

    fun refreshAppConfigStatus() {
        viewModelScope.launch(Dispatchers.IO) {
            val appConfigs = getConfiguredApps()
            val (spoofExpEnabled, thermalExpEnabled) = readExperimentalFlags()
            val spoofBadges = if (spoofExpEnabled) getActiveSpoofBadges() else emptyMap()
            val thermalPackages = if (thermalExpEnabled) getActiveThermalPackages() else emptySet()
            synchronized(appsLock) {
                apps = apps.map { app ->
                    val cfg = appConfigs[app.packageName]
                    app.copy(
                        isEnabledInConfig = cfg != null,
                        overrideBadges = cfg?.let {
                            buildOverrideBadges(it, spoofBadges[app.packageName], app.packageName in thermalPackages)
                        }.orEmpty()
                    )
                }
            }
        }
    }

    private fun readExperimentalFlags(): Pair<Boolean, Boolean> = runCatching {
        val expFile = SuFile("/data/adb/.config/DarkniusX/tools/experimental.json")
        if (!expFile.exists()) return Pair(false, false)
        val expRaw = SuFileInputStream.open(expFile).bufferedReader().use { it.readText() }
        val json = JSONObject(expRaw)
        Pair(json.optBoolean("game_spoofer", false), json.optBoolean("thermal_killer", false))
    }.getOrDefault(Pair(false, false))

    private fun getActiveThermalPackages(): Set<String> {
        val result = linkedSetOf<String>()
        runCatching {
            val thermalFile = SuFile("/data/adb/.config/DarkniusX/tools/thermal.json")
            if (!thermalFile.exists()) return result
            val raw = SuFileInputStream.open(thermalFile).bufferedReader().use { it.readText() }
            val arr = JSONObject(raw).optJSONArray("packages") ?: return result
            for (i in 0 until arr.length()) {
                val pkg = arr.optString(i, "").trim()
                if (pkg.isNotEmpty()) result.add(pkg)
            }
        }
        return result
    }

    private fun getActiveSpoofBadges(): Map<String, String> {
        val result = linkedMapOf<String, String>()
        runCatching {
            val spoofFile = SuFile("/data/adb/.config/DarkniusX/tools/spoof.json")
            if (!spoofFile.exists()) return result
            val spoofRaw = SuFileInputStream.open(spoofFile).bufferedReader().use { it.readText() }
            val pkgsObj = JSONObject(spoofRaw).optJSONObject("packages") ?: return result
            val shortNames = mapOf(
                "rog_phone_9_pro" to "ROG 9 Pro",
                "rog_phone_8_pro" to "ROG 8 Pro",
                "redmagic_10_pro" to "RedMagic 10 Pro",
                "redmagic_9_pro" to "RedMagic 9 Pro",
                "galaxy_s25_ultra" to "S25 Ultra",
                "galaxy_s24_ultra" to "S24 Ultra",
                "xiaomi_15_ultra" to "Xiaomi 15 Ultra",
                "oneplus_13" to "OnePlus 13",
                "iqoo_13" to "iQOO 13",
                "poco_f6_pro" to "POCO F6 Pro"
            )
            val keys = pkgsObj.keys()
            while (keys.hasNext()) {
                val pkg = keys.next()
                val entry = pkgsObj.optJSONObject(pkg) ?: continue
                val preset = entry.optString("preset", "").trim()
                if (preset.isEmpty()) continue
                val label = if (preset == "custom") {
                    val customObj = entry.optJSONObject("custom")
                    customObj?.optString("name", "")?.trim().orEmpty()
                        .ifEmpty { customObj?.optString("model", "")?.trim().orEmpty() }
                        .ifEmpty { "Custom" }
                } else {
                    shortNames[preset] ?: preset
                }
                result[pkg] = "Spoof: $label"
            }
        }
        return result
    }

    private fun getConfiguredApps(): Map<String, AppConfig> {
        val result = linkedMapOf<String, AppConfig>()
        try {
            val mirrorFile = File(mirrorPath)
            val content = if (mirrorFile.exists()) {
                mirrorFile.readText()
            } else {
                val file = SuFile(configPath)
                if (file.exists()) {
                    SuFileInputStream.open(file).bufferedReader().use { it.readText() }
                } else ""
            }
            if (content.isNotBlank()) {
                val decoded = runCatching {
                    jsonHandler.decodeFromString<Map<String, AppConfig>>(content)
                }.getOrNull()
                if (decoded != null) {
                    result.putAll(decoded)
                } else {
                    val json = JSONObject(content)
                    json.keys().forEach { result[it] = AppConfig() }
                }
            }
        } catch (e: Exception) {
            e.printStackTrace()
        }
        return result
    }

    private fun buildOverrideBadges(
        cfg: AppConfig,
        spoofBadge: String? = null,
        thermalEnabled: Boolean = false
    ): List<String> {
        val badges = mutableListOf<String>()

        if (!spoofBadge.isNullOrBlank()) {
            badges.add(spoofBadge)
        }

        val lod = cfg.pixel_lod.trim().lowercase(JavaLocale.US)
        when {
            lod in listOf("1", "2", "3", "4") -> badges.add("+$lod LOD")
            lod == "off" -> badges.add("LOD Off")
        }

        val rr = cfg.refresh_rate.trim()
        if (rr.isNotEmpty() && !rr.equals("default", ignoreCase = true)) {
            badges.add(if (rr.endsWith("hz", ignoreCase = true)) rr else "${rr}Hz")
        }

        val scale = cfg.resolution_downscale.trim()
        if (scale.isNotEmpty() && !scale.equals("default", ignoreCase = true)) {
            badges.add(if (scale.contains('.')) "${scale}x" else "${scale}%")
        }

        when (cfg.renderer.trim().lowercase(JavaLocale.US)) {
            "skiavk" -> badges.add("Vulkan")
            "skiavkthreaded" -> badges.add("Vulkan+")
            "skiagl" -> badges.add("OpenGL")
            "skiaglthreaded" -> badges.add("OpenGL+")
        }

        if (cfg.game_preload.equals("true", ignoreCase = true)) badges.add("Preload")
        if (cfg.bypass_charging.equals("true", ignoreCase = true)) badges.add("Standby")
        if (cfg.perf_lite_mode.equals("true", ignoreCase = true)) badges.add("Lite")
        if (cfg.app_priority.equals("true", ignoreCase = true)) badges.add("Priority")
        if (cfg.dnd_on_gaming.equals("true", ignoreCase = true)) badges.add("DND")
        if (thermalEnabled) badges.add("Thermal")

        return badges
    }
}
