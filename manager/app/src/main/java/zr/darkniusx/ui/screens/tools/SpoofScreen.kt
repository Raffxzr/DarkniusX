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

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.screens.tools

import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.DoNotDisturbOn
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.data.SpoofDeviceProfile
import zr.darkniusx.data.SpoofPackageAssignment
import zr.darkniusx.data.SpoofPreset
import zr.darkniusx.data.SpoofStatus
import zr.darkniusx.ui.component.AZenithSheet
import zr.darkniusx.ui.component.ConfirmDialogHost
import zr.darkniusx.ui.component.ExpressiveInfoCard
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.PackageIconImage
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.SheetItem
import zr.darkniusx.ui.component.SheetRowStyle
import zr.darkniusx.ui.component.SkeletonSettingsList
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.bottomShape
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.component.middleShape
import zr.darkniusx.ui.component.rememberConfirmDialog
import zr.darkniusx.ui.component.topShape
import zr.darkniusx.ui.navigation.rememberScopedStoreOwner
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolBadgePill
import zr.darkniusx.ui.screens.ToolEmptyState
import zr.darkniusx.ui.screens.ToolErrorCard
import zr.darkniusx.ui.screens.ToolRebootBanner
import zr.darkniusx.ui.screens.ToolSearchField
import zr.darkniusx.ui.screens.ToolSectionTitle
import zr.darkniusx.ui.screens.ToolSubTopAppBar
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.viewmodel.ToolsViewModel
import java.util.Locale

private enum class SpoofAppFilter {
    ALL,
    GAMES,
    SPOOFED
}

@Composable
fun SpoofScreen(
    navController: NavController,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val context = LocalContext.current
    val listState = rememberLazyListState()
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val colorScheme = MaterialTheme.colorScheme
    val motionScheme = MaterialTheme.motionScheme
    val cornerMul = currentPersonalization().cornerMultiplier

    var status by remember { mutableStateOf(toolsViewModel.spoofStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }
    val hasCached = remember { status != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(SpoofAppFilter.ALL) }
    var pickerApp by remember { mutableStateOf<InstalledAppMeta?>(null) }
    var customEditorApp by remember { mutableStateOf<InstalledAppMeta?>(null) }
    var pendingExportPackage by remember { mutableStateOf<String?>(null) }
    val mutationMutex = remember { Mutex() }

    val exportSpoofLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/json")
    ) { uri ->
        val targetPkg = pendingExportPackage
        pendingExportPackage = null
        uri?.let { outUri ->
            scope.launch {
                val res = DarkniusToolsRepository.spoofExport(targetPkg)
                res.fold(
                    onSuccess = { payload ->
                        val wrote = withContext(Dispatchers.IO) {
                            runCatching {
                                context.contentResolver.openOutputStream(outUri)?.use { stream ->
                                    stream.write(payload.toByteArray(Charsets.UTF_8))
                                } ?: error("Unable to open output stream")
                            }
                        }
                        wrote.fold(
                            onSuccess = {
                                snackbarHostState.currentSnackbarData?.dismiss()
                                snackbarHostState.showSnackbar(
                                    context.getString(R.string.spoof_export_success)
                                )
                            },
                            onFailure = { err ->
                                snackbarHostState.currentSnackbarData?.dismiss()
                                snackbarHostState.showSnackbar(
                                    err.message ?: context.getString(R.string.spoof_export_failed)
                                )
                            }
                        )
                    },
                    onFailure = { err ->
                        snackbarHostState.currentSnackbarData?.dismiss()
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.spoof_export_failed)
                        )
                    }
                )
            }
        }
    }

    val importSpoofLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        uri?.let { inUri ->
            scope.launch {
                val readRes = withContext(Dispatchers.IO) {
                    runCatching {
                        context.contentResolver.openInputStream(inUri)?.bufferedReader(Charsets.UTF_8)?.use {
                            it.readText()
                        } ?: error("Unable to open selected file")
                    }
                }
                readRes.fold(
                    onSuccess = { rawJson ->
                        mutationMutex.withLock {
                            DarkniusToolsRepository.spoofImport(rawJson).fold(
                                onSuccess = { imported ->
                                    status = imported.status
                                    toolsViewModel.updateSpoof(imported.status)
                                    errorMsg = null
                                    snackbarHostState.currentSnackbarData?.dismiss()
                                    snackbarHostState.showSnackbar(
                                        context.getString(
                                            R.string.spoof_import_success,
                                            imported.importedCount
                                        )
                                    )
                                },
                                onFailure = { err ->
                                    snackbarHostState.currentSnackbarData?.dismiss()
                                    snackbarHostState.showSnackbar(
                                        err.message ?: context.getString(R.string.spoof_import_failed)
                                    )
                                }
                            )
                        }
                    },
                    onFailure = { err ->
                        snackbarHostState.currentSnackbarData?.dismiss()
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.spoof_import_failed)
                        )
                    }
                )
            }
        }
    }

    val rebootConfirmDialog = rememberConfirmDialog(
        onConfirm = { Shell.cmd("svc power reboot || reboot").submit() }
    )
    ConfirmDialogHost(handle = rebootConfirmDialog)

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        coroutineScope {
            val statusDef = async(Dispatchers.IO) { DarkniusToolsRepository.spoofStatus() }
            val appsDef = async(Dispatchers.IO) { toolsViewModel.ensureInstalledApps(context) }
            val statusRes = statusDef.await()
            val apps = appsDef.await()
            installedApps = apps
            statusRes.fold(
                onSuccess = {
                    status = it
                    toolsViewModel.updateSpoof(it)
                },
                onFailure = { errorMsg = it.message ?: context.getString(R.string.tools_status_unknown) }
            )
        }
        isLoading = false
    }

    LaunchedEffect(Unit) {
        loadData(initial = !hasCached)
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState
    )

    val assignments by remember(status) {
        derivedStateOf { status?.packages.orEmpty() }
    }
    val presets by remember(status) {
        derivedStateOf { status?.presets.orEmpty() }
    }
    val presetById by remember(presets) {
        derivedStateOf { presets.associateBy { it.id } }
    }

    val eligibleApps by remember(installedApps) {
        derivedStateOf {
            installedApps.filter { app -> !DarkniusToolsRepository.isSpoofProtected(app) }
        }
    }

    val filteredApps by remember(eligibleApps, searchQuery, activeFilter, assignments) {
        derivedStateOf {
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            eligibleApps.filter { app ->
                val matchesQuery = q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
                val matchesFilter = when (activeFilter) {
                    SpoofAppFilter.ALL -> true
                    SpoofAppFilter.GAMES -> app.isGame
                    SpoofAppFilter.SPOOFED -> assignments.containsKey(app.packageName)
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { assignments.containsKey(it.packageName) }
                    .thenByDescending { it.isGame }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun showSavedSnackbarWithForceStop(app: InstalledAppMeta, message: String) {
        scope.launch {
            snackbarHostState.currentSnackbarData?.dismiss()
            val result = snackbarHostState.showSnackbar(
                message = message,
                actionLabel = context.getString(R.string.spoof_action_force_stop),
                duration = SnackbarDuration.Long
            )
            if (result == SnackbarResult.ActionPerformed) {
                DarkniusToolsRepository.spoofForceStop(app.packageName).fold(
                    onSuccess = {
                        snackbarHostState.showSnackbar(
                            context.getString(R.string.spoof_force_stopped_snackbar, app.label)
                        )
                    },
                    onFailure = { err ->
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.tools_status_unknown)
                        )
                    }
                )
            }
        }
    }

    fun applyPreset(app: InstalledAppMeta, preset: SpoofPreset) {
        val prev = status
        if (prev != null) {
            val nextMap = prev.packages.toMutableMap()
            nextMap[app.packageName] = SpoofPackageAssignment(preset = preset.id, custom = null)
            val optimistic = prev.copy(packages = nextMap, activeCount = nextMap.size)
            status = optimistic
            toolsViewModel.updateSpoof(optimistic)
        }
        scope.launch {
            var successMsg: String? = null
            var failureMsg: String? = null
            mutationMutex.withLock {
                DarkniusToolsRepository.spoofSetPackage(app.packageName, preset.id).fold(
                    onSuccess = { updated ->
                        status = updated
                        toolsViewModel.updateSpoof(updated)
                        errorMsg = null
                        successMsg = context.getString(R.string.spoof_saved_snackbar, app.label, preset.displayName)
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateSpoof(prev)
                        }
                        failureMsg = err.message ?: context.getString(R.string.tools_status_unknown)
                    }
                )
            }
            successMsg?.let { showSavedSnackbarWithForceStop(app, it) }
            failureMsg?.let {
                snackbarHostState.currentSnackbarData?.dismiss()
                snackbarHostState.showSnackbar(it)
            }
        }
    }

    fun applyCustomProfile(app: InstalledAppMeta, profile: SpoofDeviceProfile) {
        val prev = status
        if (prev != null) {
            val nextMap = prev.packages.toMutableMap()
            nextMap[app.packageName] = SpoofPackageAssignment(preset = "custom", custom = profile)
            val optimistic = prev.copy(packages = nextMap, activeCount = nextMap.size)
            status = optimistic
            toolsViewModel.updateSpoof(optimistic)
        }
        scope.launch {
            var successMsg: String? = null
            var failureMsg: String? = null
            mutationMutex.withLock {
                DarkniusToolsRepository.spoofSetCustom(app.packageName, profile).fold(
                    onSuccess = { updated ->
                        status = updated
                        toolsViewModel.updateSpoof(updated)
                        errorMsg = null
                        val label = profile.name.ifBlank { profile.model }
                        successMsg = context.getString(R.string.spoof_saved_snackbar, app.label, label)
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateSpoof(prev)
                        }
                        failureMsg = err.message ?: context.getString(R.string.tools_status_unknown)
                    }
                )
            }
            successMsg?.let { showSavedSnackbarWithForceStop(app, it) }
            failureMsg?.let {
                snackbarHostState.currentSnackbarData?.dismiss()
                snackbarHostState.showSnackbar(it)
            }
        }
    }

    fun clearPackage(app: InstalledAppMeta) {
        val prev = status
        if (prev != null) {
            val nextMap = prev.packages.toMutableMap()
            nextMap.remove(app.packageName)
            val optimistic = prev.copy(packages = nextMap, activeCount = nextMap.size)
            status = optimistic
            toolsViewModel.updateSpoof(optimistic)
        }
        scope.launch {
            var successMsg: String? = null
            var failureMsg: String? = null
            mutationMutex.withLock {
                DarkniusToolsRepository.spoofClearPackage(app.packageName).fold(
                    onSuccess = { updated ->
                        status = updated
                        toolsViewModel.updateSpoof(updated)
                        errorMsg = null
                        successMsg = context.getString(R.string.spoof_cleared_snackbar, app.label)
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateSpoof(prev)
                        }
                        failureMsg = err.message ?: context.getString(R.string.tools_status_unknown)
                    }
                )
            }
            successMsg?.let { showSavedSnackbarWithForceStop(app, it) }
            failureMsg?.let {
                snackbarHostState.currentSnackbarData?.dismiss()
                snackbarHostState.showSnackbar(it)
            }
        }
    }

    val currentPickerApp = pickerApp
    if (currentPickerApp != null) {
        val existing = assignments[currentPickerApp.packageName]
        val sheetItems = buildList {
            add(
                SheetItem(
                    label = stringResource(R.string.spoof_preset_off),
                    summary = stringResource(R.string.spoof_preset_off_summary),
                    icon = Icons.Rounded.DoNotDisturbOn,
                    selected = existing == null
                )
            )
            presets.forEach { preset ->
                add(
                    SheetItem(
                        label = preset.displayName,
                        summary = "${preset.model} • ${preset.manufacturer}",
                        icon = Icons.Rounded.Smartphone,
                        selected = existing?.preset == preset.id
                    )
                )
            }
            add(
                SheetItem(
                    label = stringResource(R.string.spoof_preset_custom),
                    summary = existing?.custom?.let { c ->
                        val label = c.name.ifBlank { c.model }
                        "$label (${c.model})"
                    } ?: stringResource(R.string.spoof_preset_custom_summary),
                    icon = Icons.Rounded.Tune,
                    selected = existing?.preset == "custom"
                )
            )
            if (existing != null) {
                add(
                    SheetItem(
                        label = stringResource(R.string.spoof_export_single_action),
                        summary = stringResource(R.string.spoof_export_single_desc),
                        icon = Icons.Rounded.FileUpload,
                        selected = false
                    )
                )
            }
        }

        AZenithSheet(
            show = true,
            onDismiss = { pickerApp = null },
            title = currentPickerApp.label,
            subtitle = stringResource(R.string.spoof_sheet_subtitle, currentPickerApp.packageName),
            style = SheetRowStyle.SingleSelect,
            items = sheetItems,
            onItemClick = { index ->
                pickerApp = null
                val customIdx = presets.size + 1
                when {
                    index == 0 -> clearPackage(currentPickerApp)
                    index in 1..presets.size -> applyPreset(currentPickerApp, presets[index - 1])
                    index == customIdx -> customEditorApp = currentPickerApp
                    else -> {
                        pendingExportPackage = currentPickerApp.packageName
                        exportSpoofLauncher.launch("DarkniusX_Spoof_${currentPickerApp.packageName}.json")
                    }
                }
            }
        )
    }

    val editorApp = customEditorApp
    if (editorApp != null) {
        val existingCustom = assignments[editorApp.packageName]?.custom
        CustomSpoofProfileDialog(
            appLabel = editorApp.label,
            initial = existingCustom,
            onDismiss = { customEditorApp = null },
            onSave = { profile ->
                customEditorApp = null
                applyCustomProfile(editorApp, profile)
            }
        )
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.spoof_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        onClick = { importSpoofLauncher.launch(arrayOf("application/json", "text/plain", "*/*")) }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.FileDownload,
                            contentDescription = stringResource(R.string.spoof_import_action)
                        )
                    }
                    IconButton(
                        enabled = assignments.isNotEmpty(),
                        onClick = {
                            pendingExportPackage = null
                            val ts = java.text.SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US)
                                .format(java.util.Date())
                            exportSpoofLauncher.launch("DarkniusX_Spoof_Profiles_$ts.json")
                        }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.FileUpload,
                            contentDescription = stringResource(R.string.spoof_export_action)
                        )
                    }
                    IconButton(onClick = { scope.launch { loadData(initial = false) } }) {
                        Icon(
                            imageVector = Icons.Rounded.Refresh,
                            contentDescription = stringResource(R.string.tools_cd_refresh)
                        )
                    }
                }
            )
        },
        snackbarHost = { ZenithSnackbarHost(snackbarHostState) },
        containerColor = ScaffoldContainerColor(colorScheme.surface),
        contentColor = ScaffoldContentColor()
    ) { innerPadding ->
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .hazePageSource()
                .gamepadScreenEntry(scopeKey = "subscreen:tools_spoof"),
            contentPadding = PaddingValues(
                top = innerPadding.calculateTopPadding() + 8.dp,
                start = 16.dp,
                end = 16.dp,
                bottom = 16.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            )
        ) {
            if (isLoading) {
                item {
                    Text(
                        text = stringResource(R.string.spoof_loading),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 8.dp)
                    )
                    SkeletonSettingsList(rowCount = 5)
                }
                return@LazyColumn
            }

            errorMsg?.let { err ->
                item {
                    ToolErrorCard(
                        message = err,
                        onRetry = { scope.launch { loadData(initial = true) } }
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                }
            }

            val current = status
            if (current != null) {
                val zygisk = current.zygisk
                val providerLabel = DarkniusToolsRepository.formatZygiskProviderName(zygisk.provider)

                item {
                    when {
                        !zygisk.detected -> {
                            Surface(
                                modifier = Modifier.fillMaxWidth(),
                                shape = azShape(24.dp),
                                color = colorScheme.errorContainer,
                                contentColor = colorScheme.onErrorContainer
                            ) {
                                Column(
                                    modifier = Modifier.padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.WarningAmber,
                                            contentDescription = null,
                                            modifier = Modifier.size(22.dp)
                                        )
                                        Text(
                                            text = stringResource(R.string.spoof_zygisk_missing_title),
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.Bold
                                        )
                                    }
                                    Text(
                                        text = stringResource(R.string.spoof_zygisk_missing_body),
                                        style = MaterialTheme.typography.bodySmall
                                    )
                                }
                            }
                        }

                        !zygisk.moduleInstalled -> {
                            Surface(
                                modifier = Modifier.fillMaxWidth(),
                                shape = azShape(24.dp),
                                color = colorScheme.errorContainer,
                                contentColor = colorScheme.onErrorContainer
                            ) {
                                Column(
                                    modifier = Modifier.padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.WarningAmber,
                                            contentDescription = null,
                                            modifier = Modifier.size(22.dp)
                                        )
                                        Text(
                                            text = stringResource(R.string.spoof_zygisk_module_missing_title),
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.Bold
                                        )
                                    }
                                    Text(
                                        text = stringResource(R.string.spoof_zygisk_module_missing_body),
                                        style = MaterialTheme.typography.bodySmall
                                    )
                                }
                            }
                        }

                        zygisk.rebootRequired -> {
                            ToolRebootBanner(
                                title = stringResource(R.string.spoof_zygisk_reboot_title),
                                body = stringResource(R.string.spoof_zygisk_reboot_body, providerLabel),
                                onRebootClick = {
                                    rebootConfirmDialog.showConfirm(
                                        title = context.getString(R.string.spoof_zygisk_reboot_title),
                                        content = context.getString(R.string.spoof_zygisk_reboot_body, providerLabel),
                                        confirm = context.getString(R.string.tools_reboot_now),
                                        dismiss = context.getString(android.R.string.cancel)
                                    )
                                }
                            )
                        }

                        else -> {
                            ExpressiveList(
                                content = listOf {
                                    ExpressiveInfoCard(
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.CheckCircle,
                                                contentDescription = null
                                            )
                                        },
                                        supportingContent = {
                                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                                Row(
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                                ) {
                                                    Text(
                                                        text = stringResource(R.string.spoof_zygisk_active_title, providerLabel),
                                                        style = MaterialTheme.typography.titleSmall,
                                                        fontWeight = FontWeight.Bold,
                                                        color = colorScheme.onSurface
                                                    )
                                                    ToolBadgePill(
                                                        text = stringResource(R.string.exp_badge),
                                                        color = colorScheme.tertiary
                                                    )
                                                }
                                                Text(
                                                    text = stringResource(R.string.spoof_zygisk_active_body),
                                                    style = MaterialTheme.typography.bodySmall,
                                                    color = colorScheme.onSurfaceVariant
                                                )
                                            }
                                        }
                                    )
                                }
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                item {
                    ExpressiveList(
                        content = listOf {
                            ExpressiveInfoCard(
                                leadingContent = {
                                    LeadingIcon(icon = Icons.Rounded.Info, contentDescription = null)
                                },
                                supportingContent = {
                                    Text(
                                        text = stringResource(R.string.spoof_scope_note),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colorScheme.onSurfaceVariant
                                    )
                                }
                            )
                        }
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.tools_section_apps))
                    ToolSearchField(
                        query = searchQuery,
                        onQueryChange = { searchQuery = it },
                        placeholder = stringResource(R.string.spoof_search_placeholder)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        FilterChip(
                            selected = activeFilter == SpoofAppFilter.ALL,
                            onClick = { activeFilter = SpoofAppFilter.ALL },
                            label = { Text(stringResource(R.string.spoof_filter_all)) }
                        )
                        FilterChip(
                            selected = activeFilter == SpoofAppFilter.GAMES,
                            onClick = { activeFilter = SpoofAppFilter.GAMES },
                            label = { Text(stringResource(R.string.spoof_filter_games)) }
                        )
                        FilterChip(
                            selected = activeFilter == SpoofAppFilter.SPOOFED,
                            onClick = { activeFilter = SpoofAppFilter.SPOOFED },
                            label = {
                                Text("${stringResource(R.string.spoof_filter_spoofed)} (${assignments.size})")
                            }
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (filteredApps.isEmpty()) {
                    item {
                        ToolEmptyState(message = stringResource(R.string.spoof_empty_list))
                    }
                } else {
                    itemsIndexed(
                        items = filteredApps,
                        key = { _, app -> app.packageName }
                    ) { index, app ->
                        val assignment = assignments[app.packageName]
                        val badgeLabel = assignment?.let {
                            resolveAssignmentBadge(context, it, presetById)
                        }
                        val itemShape = when {
                            filteredApps.size == 1 -> azShape(24.dp)
                            index == 0 -> topShape(cornerMul)
                            index == filteredApps.lastIndex -> bottomShape(cornerMul)
                            else -> middleShape(cornerMul)
                        }

                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .animateItem(
                                    placementSpec = motionScheme.defaultSpatialSpec()
                                )
                                .padding(bottom = if (index < filteredApps.lastIndex) 2.dp else 0.dp)
                                .clip(itemShape),
                            shape = itemShape,
                            color = colorScheme.surfaceContainerLow
                        ) {
                            ExpressiveListItem(
                                onClick = { pickerApp = app },
                                leadingContent = {
                                    PackageIconImage(
                                        packageName = app.packageName,
                                        contentDescription = app.label,
                                        size = 40.dp
                                    )
                                },
                                headlineContent = {
                                    Text(
                                        text = app.label,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                },
                                supportingContent = {
                                    Text(
                                        text = app.packageName,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                },
                                trailingContent = {
                                    if (badgeLabel != null) {
                                        ToolBadgePill(
                                            text = badgeLabel,
                                            color = colorScheme.primary
                                        )
                                    } else {
                                        Icon(
                                            imageVector = Icons.Rounded.Devices,
                                            contentDescription = null,
                                            tint = colorScheme.onSurfaceVariant.copy(alpha = 0.5f),
                                            modifier = Modifier.size(20.dp)
                                        )
                                    }
                                }
                            )
                        }
                    }
                }
            }
        }
    }
}

private fun resolveAssignmentBadge(
    context: Context,
    assignment: SpoofPackageAssignment,
    presetById: Map<String, SpoofPreset>
): String {
    if (assignment.preset == "custom") {
        val customName = assignment.custom?.name?.trim().orEmpty()
        return customName.ifEmpty {
            assignment.custom?.model?.trim().orEmpty().ifEmpty {
                context.getString(R.string.spoof_badge_custom)
            }
        }
    }
    val preset = presetById[assignment.preset]
    return preset?.shortName?.ifBlank { preset.displayName } ?: assignment.preset
}

private fun isPrintableAsciiWithinLimit(value: String): Boolean {
    return value.length <= 128 && value.all { ch -> ch.code in 0x20..0x7E }
}

@Composable
private fun CustomSpoofProfileDialog(
    appLabel: String,
    initial: SpoofDeviceProfile?,
    onDismiss: () -> Unit,
    onSave: (SpoofDeviceProfile) -> Unit
) {
    var name by remember { mutableStateOf(initial?.name.orEmpty()) }
    var manufacturer by remember { mutableStateOf(initial?.manufacturer.orEmpty()) }
    var brand by remember { mutableStateOf(initial?.brand.orEmpty()) }
    var model by remember { mutableStateOf(initial?.model.orEmpty()) }
    var device by remember { mutableStateOf(initial?.device.orEmpty()) }
    var product by remember { mutableStateOf(initial?.product.orEmpty()) }
    var hardware by remember { mutableStateOf(initial?.hardware.orEmpty()) }
    var board by remember { mutableStateOf(initial?.board.orEmpty()) }
    var fingerprint by remember { mutableStateOf(initial?.fingerprint.orEmpty()) }
    var buildId by remember { mutableStateOf(initial?.id.orEmpty()) }
    var socModel by remember { mutableStateOf(initial?.socModel.orEmpty()) }
    var socManufacturer by remember { mutableStateOf(initial?.socManufacturer.orEmpty()) }
    var validationError by remember { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = {
            Column {
                Text(stringResource(R.string.spoof_custom_dialog_title))
                Text(
                    text = appLabel,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (validationError) {
                    Text(
                        text = stringResource(R.string.spoof_custom_required_error),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error
                    )
                }
                SpoofFieldInput(name, { name = it }, stringResource(R.string.spoof_custom_field_name))
                SpoofFieldInput(manufacturer, { manufacturer = it }, stringResource(R.string.spoof_custom_field_manufacturer))
                SpoofFieldInput(brand, { brand = it }, stringResource(R.string.spoof_custom_field_brand))
                SpoofFieldInput(model, { model = it }, stringResource(R.string.spoof_custom_field_model))
                SpoofFieldInput(device, { device = it }, stringResource(R.string.spoof_custom_field_device))
                SpoofFieldInput(product, { product = it }, stringResource(R.string.spoof_custom_field_product))
                SpoofFieldInput(hardware, { hardware = it }, stringResource(R.string.spoof_custom_field_hardware))
                SpoofFieldInput(board, { board = it }, stringResource(R.string.spoof_custom_field_board))
                SpoofFieldInput(fingerprint, { fingerprint = it }, stringResource(R.string.spoof_custom_field_fingerprint))
                SpoofFieldInput(buildId, { buildId = it }, stringResource(R.string.spoof_custom_field_id))
                SpoofFieldInput(socModel, { socModel = it }, stringResource(R.string.spoof_custom_field_soc_model))
                SpoofFieldInput(socManufacturer, { socManufacturer = it }, stringResource(R.string.spoof_custom_field_soc_manufacturer))
            }
        },
        confirmButton = {
            TextButton(
                onClick = {
                    val required = listOf(manufacturer, brand, model, device, product)
                    val all = listOf(
                        name, manufacturer, brand, model, device, product,
                        hardware, board, fingerprint, buildId, socModel, socManufacturer
                    )
                    val valid = required.all { it.trim().isNotEmpty() } &&
                        all.all { isPrintableAsciiWithinLimit(it.trim()) }
                    if (!valid) {
                        validationError = true
                    } else {
                        onSave(
                            SpoofDeviceProfile(
                                name = name.trim(),
                                manufacturer = manufacturer.trim(),
                                brand = brand.trim(),
                                model = model.trim(),
                                device = device.trim(),
                                product = product.trim(),
                                hardware = hardware.trim(),
                                board = board.trim(),
                                fingerprint = fingerprint.trim(),
                                id = buildId.trim(),
                                socModel = socModel.trim(),
                                socManufacturer = socManufacturer.trim()
                            )
                        )
                    }
                }
            ) {
                Text(stringResource(R.string.spoof_custom_save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(android.R.string.cancel))
            }
        }
    )
}

@Composable
private fun SpoofFieldInput(
    value: String,
    onValueChange: (String) -> Unit,
    label: String
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
}
