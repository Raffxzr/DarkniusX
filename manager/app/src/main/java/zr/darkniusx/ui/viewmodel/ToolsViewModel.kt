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

package zr.darkniusx.ui.viewmodel

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import zr.darkniusx.data.AndroidUserInfo
import zr.darkniusx.data.AppsListResponse
import zr.darkniusx.data.CleanerStatus
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DiagnosticsReport
import zr.darkniusx.data.DozeStatus
import zr.darkniusx.data.ExperimentalStatus
import zr.darkniusx.data.FlushStatus
import zr.darkniusx.data.FstrimStatus
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.data.LodStatus
import zr.darkniusx.data.SpoofStatus
import zr.darkniusx.data.ThermalStatus

/**
 * Shared state holder for the Tools tab and its subscreens, scoped to the main navigation graph.
 * Pre-fetches summaries in the background so opening Tools or entering any subscreen renders immediately.
 */
class ToolsViewModel : ViewModel() {
    var lodStatus by mutableStateOf<LodStatus?>(null)
        private set
    var flushStatus by mutableStateOf<FlushStatus?>(null)
        private set
    var cleanerStatus by mutableStateOf<CleanerStatus?>(null)
        private set
    var fstrimStatus by mutableStateOf<FstrimStatus?>(null)
        private set
    var dozeStatus by mutableStateOf<DozeStatus?>(null)
        private set
    var experimentalStatus by mutableStateOf<ExperimentalStatus?>(null)
        private set
    var spoofStatus by mutableStateOf<SpoofStatus?>(null)
        private set
    var thermalStatus by mutableStateOf<ThermalStatus?>(null)
        private set
    var diagnosticsReport by mutableStateOf<DiagnosticsReport?>(null)
        private set
    var appsUsers by mutableStateOf<List<AndroidUserInfo>>(emptyList())
        private set
    var selectedUserId by mutableIntStateOf(-1)
        private set
    var appsResponse by mutableStateOf<AppsListResponse?>(null)
        private set
    var installedApps by mutableStateOf<List<InstalledAppMeta>>(emptyList())
        private set
    val cachedAppLabels = mutableStateMapOf<String, String>()

    var hubError by mutableStateOf<String?>(null)
        private set
    var hubPartialError by mutableStateOf(false)
        private set
    var isRefreshingHub by mutableStateOf(false)
        private set
    var hasLoadedHub by mutableStateOf(false)
        private set

    fun ensureHubLoaded(context: Context) {
        if (!hasLoadedHub && !isRefreshingHub) {
            refreshHub(context)
        }
    }

    fun refreshHub(context: Context) {
        if (isRefreshingHub) return
        val appContext = context.applicationContext
        viewModelScope.launch {
            isRefreshingHub = true
            try {
                coroutineScope {
                    val lodDef = async(Dispatchers.IO) { DarkniusToolsRepository.lodStatus() }
                    val flushDef = async(Dispatchers.IO) { DarkniusToolsRepository.flushStatus() }
                    val cleanerDef = async(Dispatchers.IO) { DarkniusToolsRepository.cleanerStatus() }
                    val fstrimDef = async(Dispatchers.IO) { DarkniusToolsRepository.fstrimStatus() }
                    val dozeDef = async(Dispatchers.IO) { DarkniusToolsRepository.dozeStatus() }
                    val expDef = async(Dispatchers.IO) { DarkniusToolsRepository.experimentalStatus() }
                    val usersDef = async(Dispatchers.IO) { DarkniusToolsRepository.appsUsers() }
                    val installedDef = async(Dispatchers.IO) {
                        if (installedApps.isEmpty()) DarkniusToolsRepository.loadInstalledApps(appContext)
                        else installedApps
                    }

                    val exp = expDef.await()
                    val expValue = exp.getOrNull()
                    val spoofDef = if (expValue?.gameSpoofer == true) {
                        async(Dispatchers.IO) { DarkniusToolsRepository.spoofStatus() }
                    } else {
                        null
                    }
                    val thermalDef = if (expValue?.thermalKiller == true) {
                        async(Dispatchers.IO) { DarkniusToolsRepository.thermalStatus() }
                    } else {
                        null
                    }

                    val lod = lodDef.await()
                    val flush = flushDef.await()
                    val cleaner = cleanerDef.await()
                    val fstrim = fstrimDef.await()
                    val doze = dozeDef.await()
                    val usersRes = usersDef.await()
                    val loadedInstalled = installedDef.await()

                    val resolvedUsers = usersRes.getOrNull()?.users?.ifEmpty {
                        listOf(AndroidUserInfo(id = 0, name = "Owner", running = true))
                    } ?: appsUsers.ifEmpty {
                        listOf(AndroidUserInfo(id = 0, name = "Owner", running = true))
                    }
                    val targetUid = if (selectedUserId >= 0 && resolvedUsers.any { it.id == selectedUserId }) {
                        selectedUserId
                    } else {
                        resolvedUsers.firstOrNull { it.running }?.id ?: resolvedUsers.first().id
                    }
                    val apps = withContext(Dispatchers.IO) {
                        DarkniusToolsRepository.appsList(targetUid)
                    }

                    val spoof = spoofDef?.await()
                    val thermal = thermalDef?.await()

                    if (loadedInstalled.isNotEmpty()) {
                        installedApps = loadedInstalled
                        loadedInstalled.forEach { cachedAppLabels[it.packageName] = it.label }
                    }
                    lod.onSuccess { lodStatus = it }
                    flush.onSuccess { flushStatus = it }
                    cleaner.onSuccess { cleanerStatus = it }
                    fstrim.onSuccess { fstrimStatus = it }
                    doze.onSuccess { dozeStatus = it }
                    exp.onSuccess { status ->
                        experimentalStatus = status
                        if (!status.thermalKiller) {
                            thermalStatus = null
                        }
                    }
                    spoof?.onSuccess { spoofStatus = it }
                    thermal?.onSuccess { thermalStatus = it }
                    if (usersRes.isSuccess) {
                        appsUsers = resolvedUsers
                    }
                    apps.onSuccess { resp ->
                        appsResponse = resp
                        selectedUserId = resp.userId
                    }

                    val errors = listOfNotNull(
                        lod.exceptionOrNull()?.let { err -> "Pixel LOD Scaler: ${err.message ?: err.javaClass.simpleName}" },
                        flush.exceptionOrNull()?.let { err -> "RAM Flush: ${err.message ?: err.javaClass.simpleName}" },
                        cleaner.exceptionOrNull()?.let { err -> "Cache Cleaner: ${err.message ?: err.javaClass.simpleName}" },
                        fstrim.exceptionOrNull()?.let { err -> "Storage Fstrim: ${err.message ?: err.javaClass.simpleName}" },
                        doze.exceptionOrNull()?.let { err -> "GMS Doze & Deep Sleep: ${err.message ?: err.javaClass.simpleName}" },
                        apps.exceptionOrNull()?.let { err -> "App Control: ${err.message ?: err.javaClass.simpleName}" }
                    )
                    val allFailed = lod.isFailure && flush.isFailure && cleaner.isFailure &&
                        fstrim.isFailure && doze.isFailure && apps.isFailure

                    hubError = errors.takeIf { it.isNotEmpty() }?.joinToString("\n")
                    hubPartialError = errors.isNotEmpty() && !allFailed
                    hasLoadedHub = true
                }
            } finally {
                isRefreshingHub = false
            }
        }
    }

    suspend fun ensureInstalledApps(context: Context, force: Boolean = false): List<InstalledAppMeta> {
        if (!force && installedApps.isNotEmpty()) return installedApps
        val appContext = context.applicationContext
        val loaded = withContext(Dispatchers.IO) {
            DarkniusToolsRepository.loadInstalledApps(appContext)
        }
        if (loaded.isNotEmpty()) {
            installedApps = loaded
            loaded.forEach { cachedAppLabels[it.packageName] = it.label }
        }
        return installedApps
    }

    fun updateLod(status: LodStatus) {
        lodStatus = status
    }

    fun updateFlush(status: FlushStatus) {
        flushStatus = status
    }

    fun updateCleaner(status: CleanerStatus) {
        cleanerStatus = status
    }

    fun updateFstrim(status: FstrimStatus) {
        fstrimStatus = status
    }

    fun updateDoze(status: DozeStatus) {
        dozeStatus = status
    }

    fun updateExperimental(status: ExperimentalStatus) {
        experimentalStatus = status
        if (!status.thermalKiller) {
            thermalStatus = null
        }
    }

    fun updateSpoof(status: SpoofStatus) {
        spoofStatus = status
    }

    fun updateThermal(status: ThermalStatus) {
        thermalStatus = status
    }

    fun updateDiagnostics(report: DiagnosticsReport) {
        diagnosticsReport = report
    }

    fun updateAppsUsers(users: List<AndroidUserInfo>) {
        appsUsers = users
    }

    fun updateAppsResponse(response: AppsListResponse) {
        appsResponse = response
        selectedUserId = response.userId
    }

    fun putAppLabels(labels: Map<String, String>) {
        cachedAppLabels.putAll(labels)
    }
}
