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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.rounded.BatterySaver
import androidx.compose.material.icons.rounded.Bedtime
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.FilterList
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Schedule
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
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
import zr.darkniusx.R
import zr.darkniusx.data.CleanerStatus
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DozeStatus
import zr.darkniusx.data.FstrimStatus
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.ui.component.AZenithSheetContent
import zr.darkniusx.ui.component.ConfirmDialogHost
import zr.darkniusx.ui.component.ConnectedToggleRow
import zr.darkniusx.ui.component.ExpressiveDropdownItem
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.ExpressiveSwitchItem
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.PackageIconImage
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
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
import zr.darkniusx.ui.screens.ToolEmptyState
import zr.darkniusx.ui.screens.ToolErrorCard
import zr.darkniusx.ui.screens.ToolRebootBanner
import zr.darkniusx.ui.screens.ToolSearchField
import zr.darkniusx.ui.screens.ToolSectionTitle
import zr.darkniusx.ui.screens.ToolSubTopAppBar
import zr.darkniusx.ui.screens.cleanerIntervalLabel
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.util.RebootManager
import zr.darkniusx.ui.viewmodel.ToolsViewModel
import java.util.Locale

private val CLEANER_INTERVAL_PRESETS_MIN = listOf(0L, 60L, 180L, 360L, 720L, 1440L)
private val DOZE_DELAY_PRESETS_SEC = listOf(10L, 30L, 60L, 120L, 300L, 600L, 1800L, 3600L)

private enum class MaintenanceTab {
    Cleaner,
    Fstrim,
    Doze;

    companion object {
        fun fromSection(section: String?): MaintenanceTab = when (section?.lowercase(Locale.US)) {
            "fstrim" -> Fstrim
            "doze" -> Doze
            else -> Cleaner
        }
    }
}

@Composable
fun MaintenanceScreen(
    navController: NavController,
    initialSection: String? = null,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val context = LocalContext.current
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val colorScheme = MaterialTheme.colorScheme
    val motionScheme = MaterialTheme.motionScheme
    val cornerMul = currentPersonalization().cornerMultiplier

    var cleanerStatus by remember { mutableStateOf(toolsViewModel.cleanerStatus) }
    var fstrimStatus by remember { mutableStateOf(toolsViewModel.fstrimStatus) }
    var dozeStatus by remember { mutableStateOf(toolsViewModel.dozeStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }

    val hasCached = remember {
        cleanerStatus != null || fstrimStatus != null || dozeStatus != null
    }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var isRunningCleaner by remember { mutableStateOf(false) }
    var isRunningFstrim by remember { mutableStateOf(false) }
    var isReplayingOverlay by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var isPartialError by remember { mutableStateOf(false) }
    val pendingReboot by RebootManager.pendingReboot.collectAsState()
    val cleanerMutex = remember { Mutex() }
    val dozeMutex = remember { Mutex() }

    var selectedTab by rememberSaveable(initialSection) {
        mutableStateOf(MaintenanceTab.fromSection(initialSection))
    }
    val listState = rememberLazyListState()

    var showExcludedSheet by remember { mutableStateOf(false) }
    var excludedSearch by remember { mutableStateOf("") }

    val rebootConfirmDialog = rememberConfirmDialog(
        onConfirm = { Shell.cmd("svc power reboot || reboot").submit() }
    )
    ConfirmDialogHost(handle = rebootConfirmDialog)

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        isPartialError = false
        coroutineScope {
            val cleanerDef = async(Dispatchers.IO) { DarkniusToolsRepository.cleanerStatus() }
            val fstrimDef = async(Dispatchers.IO) { DarkniusToolsRepository.fstrimStatus() }
            val dozeDef = async(Dispatchers.IO) { DarkniusToolsRepository.dozeStatus() }
            val appsDef = async(Dispatchers.IO) {
                toolsViewModel.ensureInstalledApps(context)
            }

            val cleanerRes = cleanerDef.await()
            val fstrimRes = fstrimDef.await()
            val dozeRes = dozeDef.await()
            installedApps = appsDef.await()

            cleanerRes.onSuccess {
                cleanerStatus = it
                toolsViewModel.updateCleaner(it)
            }
            fstrimRes.onSuccess {
                fstrimStatus = it
                toolsViewModel.updateFstrim(it)
            }
            dozeRes.onSuccess {
                dozeStatus = it
                toolsViewModel.updateDoze(it)
            }

            val taggedErrors = listOfNotNull(
                cleanerRes.exceptionOrNull()?.let { err -> "Cache Cleaner: ${err.message ?: err.javaClass.simpleName}" },
                fstrimRes.exceptionOrNull()?.let { err -> "Storage Fstrim: ${err.message ?: err.javaClass.simpleName}" },
                dozeRes.exceptionOrNull()?.let { err -> "GMS Doze & Deep Sleep: ${err.message ?: err.javaClass.simpleName}" }
            )
            if (taggedErrors.isNotEmpty()) {
                errorMsg = taggedErrors.joinToString("\n")
                isPartialError = !(cleanerRes.isFailure && fstrimRes.isFailure && dozeRes.isFailure)
            }
        }
        isLoading = false
    }

    LaunchedEffect(Unit) {
        RebootManager.refreshModuleFlag()
        loadData(initial = !hasCached)
    }

    LaunchedEffect(selectedTab) {
        if (listState.firstVisibleItemIndex > 0 || listState.firstVisibleItemScrollOffset > 0) {
            listState.scrollToItem(0)
        }
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            if (showExcludedSheet) {
                showExcludedSheet = false
            } else {
                navController.safePopBackStack()
            }
            true
        },
        onCloseOverlay = {
            if (showExcludedSheet) {
                showExcludedSheet = false
                true
            } else false
        },
        scrollState = listState
    )

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.maintenance_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        onClick = { scope.launch { loadData(initial = false) } }
                    ) {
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_maintenance"),
            contentPadding = PaddingValues(
                top = innerPadding.calculateTopPadding() + 8.dp,
                start = 16.dp,
                end = 16.dp,
                bottom = 16.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            )
        ) {
            item(key = "maintenance_tabs") {
                ConnectedToggleRow(
                    options = MaintenanceTab.entries,
                    selected = selectedTab,
                    label = { tab ->
                        when (tab) {
                            MaintenanceTab.Cleaner -> stringResource(R.string.maintenance_tab_cleaner)
                            MaintenanceTab.Fstrim -> stringResource(R.string.maintenance_tab_fstrim)
                            MaintenanceTab.Doze -> stringResource(R.string.maintenance_tab_doze)
                        }
                    },
                    onSelect = { selectedTab = it },
                    focusKeyPrefix = "maintenance.tab"
                )
                Spacer(modifier = Modifier.height(8.dp))
            }

            if (isLoading) {
                item {
                    Text(
                        text = stringResource(R.string.maintenance_loading),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(vertical = 8.dp)
                    )
                    SkeletonSettingsList(rowCount = 6)
                }
                return@LazyColumn
            }

            errorMsg?.let { err ->
                item {
                    ToolErrorCard(
                        title = stringResource(
                            if (isPartialError) R.string.tools_partial_error_title
                            else R.string.tools_error_title
                        ),
                        message = err,
                        onRetry = { scope.launch { loadData(initial = false) } }
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                }
            }

            if (pendingReboot) {
                item {
                    ToolRebootBanner(
                        onRebootClick = {
                            rebootConfirmDialog.showConfirm(
                                title = context.getString(R.string.tools_reboot_confirm_title),
                                content = context.getString(R.string.tools_reboot_confirm_body),
                                confirm = context.getString(R.string.tools_reboot_now),
                                dismiss = context.getString(android.R.string.cancel)
                            )
                        }
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                }
            }

            if (selectedTab == MaintenanceTab.Cleaner) {
                val cleaner = cleanerStatus
                if (cleaner == null) {
                    item(key = "section_cleaner_empty") {
                        ToolEmptyState(
                            message = stringResource(R.string.maintenance_section_unavailable),
                            actionLabel = stringResource(R.string.tools_retry),
                            onAction = { scope.launch { loadData(initial = false) } }
                        )
                    }
                } else {
                    item(key = "section_cleaner") {
                    ToolSectionTitle(stringResource(R.string.cleaner_section_title))

                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            val last = cleaner.lastRun
                            Text(
                                text = if (last != null) {
                                    stringResource(
                                        R.string.cleaner_last_run,
                                        last.trigger,
                                        last.filesRemoved,
                                        DarkniusToolsRepository.formatBytes(last.bytesReclaimed),
                                        last.timestamp
                                    )
                                } else {
                                    stringResource(R.string.cleaner_no_last_run)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )

                            Button(
                                onClick = {
                                    if (isRunningCleaner) return@Button
                                    scope.launch {
                                        isRunningCleaner = true
                                        DarkniusToolsRepository.cleanerRun().fold(
                                            onSuccess = { res ->
                                                cleanerStatus = cleanerStatus?.copy(lastRun = res)?.also {
                                                    toolsViewModel.updateCleaner(it)
                                                }
                                                snackbarHostState.showSnackbar(
                                                    context.getString(
                                                        R.string.cleaner_done_snackbar,
                                                        res.filesRemoved,
                                                        DarkniusToolsRepository.formatBytes(res.bytesReclaimed)
                                                    )
                                                )
                                            },
                                            onFailure = { err ->
                                                snackbarHostState.showSnackbar(
                                                    err.message ?: context.getString(R.string.tools_status_unknown)
                                                )
                                            }
                                        )
                                        isRunningCleaner = false
                                    }
                                },
                                enabled = !isRunningCleaner,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.CleaningServices,
                                    contentDescription = null,
                                    modifier = Modifier.size(18.dp)
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text(
                                    stringResource(
                                        if (isRunningCleaner) R.string.cleaner_running else R.string.cleaner_run_now
                                    )
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(10.dp))

                    val scheduleMinutes = remember(cleaner.intervalMinutes) {
                        if (cleaner.intervalMinutes in CLEANER_INTERVAL_PRESETS_MIN) {
                            CLEANER_INTERVAL_PRESETS_MIN
                        } else {
                            listOf(cleaner.intervalMinutes) + CLEANER_INTERVAL_PRESETS_MIN
                        }
                    }
                    val scheduleLabels = scheduleMinutes.map { mins ->
                        cleanerIntervalLabel(context, mins)
                    }
                    val selectedScheduleIdx = scheduleMinutes.indexOf(cleaner.intervalMinutes).coerceAtLeast(0)

                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveDropdownItem(
                                    icon = Icons.Rounded.Schedule,
                                    title = stringResource(R.string.cleaner_schedule_title),
                                    items = scheduleLabels,
                                    selectedIndex = selectedScheduleIdx,
                                    onItemSelected = { idx ->
                                        val mins = scheduleMinutes.getOrNull(idx) ?: return@ExpressiveDropdownItem
                                        if (mins == cleaner.intervalMinutes) return@ExpressiveDropdownItem
                                        val prev = cleanerStatus
                                        cleanerStatus = cleaner.copy(intervalMinutes = mins, enabled = mins > 0L).also {
                                            toolsViewModel.updateCleaner(it)
                                        }
                                        scope.launch {
                                            cleanerMutex.withLock {
                                                DarkniusToolsRepository.cleanerSetSchedule(mins).fold(
                                                    onSuccess = {
                                                        cleanerStatus = it
                                                        toolsViewModel.updateCleaner(it)
                                                    },
                                                    onFailure = { err ->
                                                        if (prev != null) {
                                                            cleanerStatus = prev
                                                            toolsViewModel.updateCleaner(prev)
                                                        }
                                                        snackbarHostState.showSnackbar(
                                                            err.message ?: context.getString(R.string.tools_status_unknown)
                                                        )
                                                    }
                                                )
                                            }
                                        }
                                    }
                                )
                            },
                            {
                                ExpressiveListItem(
                                    onClick = { showExcludedSheet = true },
                                    leadingContent = {
                                        LeadingIcon(
                                            icon = Icons.Rounded.FilterList,
                                            contentDescription = stringResource(R.string.cleaner_excluded_title)
                                        )
                                    },
                                    headlineContent = {
                                        Text(stringResource(R.string.cleaner_excluded_title))
                                    },
                                    supportingContent = {
                                        Text(
                                            stringResource(
                                                R.string.cleaner_excluded_summary,
                                                cleaner.excludedPackages.size
                                            )
                                        )
                                    },
                                    trailingContent = {
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                            contentDescription = null
                                        )
                                    }
                                )
                            }
                        )
                    )
                }
            }
            }

            if (selectedTab == MaintenanceTab.Fstrim) {
                val fstrim = fstrimStatus
                if (fstrim == null) {
                    item(key = "section_fstrim_empty") {
                        ToolEmptyState(
                            message = stringResource(R.string.maintenance_section_unavailable),
                            actionLabel = stringResource(R.string.tools_retry),
                            onAction = { scope.launch { loadData(initial = false) } }
                        )
                    }
                } else {
                    item(key = "section_fstrim") {
                    ToolSectionTitle(stringResource(R.string.fstrim_section_title))

                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Text(
                                text = stringResource(R.string.fstrim_mounts_title),
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                text = if (fstrim.writableMounts.isNotEmpty()) {
                                    fstrim.writableMounts.joinToString(", ")
                                } else {
                                    stringResource(R.string.fstrim_mounts_none)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )

                            val last = fstrim.lastRun
                            Text(
                                text = if (last != null) {
                                    stringResource(
                                        R.string.fstrim_last_run,
                                        last.timestamp,
                                        DarkniusToolsRepository.formatBytes(last.trimmedBytes),
                                        last.partitions.size
                                    )
                                } else {
                                    stringResource(R.string.fstrim_no_last_run)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )

                            FilledTonalButton(
                                onClick = {
                                    if (isRunningFstrim) return@FilledTonalButton
                                    scope.launch {
                                        isRunningFstrim = true
                                        DarkniusToolsRepository.fstrimRun().fold(
                                            onSuccess = { res ->
                                                fstrimStatus = fstrimStatus?.copy(lastRun = res)?.also {
                                                    toolsViewModel.updateFstrim(it)
                                                }
                                                snackbarHostState.showSnackbar(
                                                    context.getString(
                                                        R.string.fstrim_done_snackbar,
                                                        DarkniusToolsRepository.formatBytes(res.trimmedBytes)
                                                    )
                                                )
                                            },
                                            onFailure = { err ->
                                                snackbarHostState.showSnackbar(
                                                    err.message ?: context.getString(R.string.tools_status_unknown)
                                                )
                                            }
                                        )
                                        isRunningFstrim = false
                                    }
                                },
                                enabled = !isRunningFstrim,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Storage,
                                    contentDescription = null,
                                    modifier = Modifier.size(18.dp)
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text(
                                    stringResource(
                                        if (isRunningFstrim) R.string.fstrim_running else R.string.fstrim_run_now
                                    )
                                )
                            }

                            last?.partitions?.forEach { part ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(
                                        text = stringResource(
                                            R.string.fstrim_partition_row,
                                            part.path,
                                            part.status,
                                            part.method
                                        ),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colorScheme.onSurfaceVariant,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                    Spacer(modifier = Modifier.width(8.dp))
                                    Text(
                                        text = DarkniusToolsRepository.formatBytes(part.trimmedBytes),
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.SemiBold,
                                        color = colorScheme.onSurface
                                    )
                                }
                            }
                        }
                    }
                }
            }
            }

            if (selectedTab == MaintenanceTab.Doze) {
                val doze = dozeStatus
                if (doze == null) {
                    item(key = "section_doze_empty") {
                        ToolEmptyState(
                            message = stringResource(R.string.maintenance_section_unavailable),
                            actionLabel = stringResource(R.string.tools_retry),
                            onAction = { scope.launch { loadData(initial = false) } }
                        )
                    }
                } else {
                    item(key = "section_doze") {
                    ToolSectionTitle(stringResource(R.string.doze_section_title))

                    val runtimeText = when (doze.runtimeGmsRestricted) {
                        true -> stringResource(R.string.doze_runtime_restricted)
                        false -> stringResource(R.string.doze_runtime_unrestricted)
                        null -> stringResource(R.string.doze_runtime_unavailable)
                    }

                    val delayOptionsSec = remember(doze.screenOffDelaySecs) {
                        if (doze.screenOffDelaySecs in DOZE_DELAY_PRESETS_SEC) {
                            DOZE_DELAY_PRESETS_SEC
                        } else {
                            (listOf(doze.screenOffDelaySecs) + DOZE_DELAY_PRESETS_SEC).distinct()
                        }
                    }
                    val delayLabels = delayOptionsSec.map { sec -> dozeDelayLabel(context, sec) }
                    val selectedDelayIdx = delayOptionsSec.indexOf(doze.screenOffDelaySecs).coerceAtLeast(0)

                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.BatterySaver,
                                    title = stringResource(R.string.doze_gms_title),
                                    summary = stringResource(R.string.doze_gms_summary) + "\n" +
                                        stringResource(
                                            R.string.doze_runtime_status,
                                            runtimeText,
                                            doze.patchedCount
                                        ),
                                    checked = doze.gmsDozeEnabled,
                                    onCheckedChange = { checked ->
                                        val prev = dozeStatus
                                        val hadOverlays = (prev?.patchedCount ?: 0) > 0
                                        dozeStatus = doze.copy(gmsDozeEnabled = checked).also {
                                            toolsViewModel.updateDoze(it)
                                        }
                                        scope.launch {
                                            dozeMutex.withLock {
                                                DarkniusToolsRepository.dozeSetGms(checked).fold(
                                                    onSuccess = { updated ->
                                                        dozeStatus = updated
                                                        toolsViewModel.updateDoze(updated)
                                                        if (hadOverlays || updated.patchedCount > 0) {
                                                            RebootManager.markRebootRequired("tools_doze_overlay")
                                                        }
                                                    },
                                                    onFailure = { err ->
                                                        if (prev != null) {
                                                            dozeStatus = prev
                                                            toolsViewModel.updateDoze(prev)
                                                        }
                                                        snackbarHostState.showSnackbar(
                                                            err.message ?: context.getString(R.string.tools_status_unknown)
                                                        )
                                                    }
                                                )
                                            }
                                        }
                                    }
                                )
                            },
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.Bedtime,
                                    title = stringResource(R.string.doze_deep_sleep_title),
                                    summary = stringResource(R.string.doze_deep_sleep_summary),
                                    checked = doze.deepSleepEnabled,
                                    onCheckedChange = { checked ->
                                        val prev = dozeStatus
                                        val delaySecs = doze.screenOffDelaySecs
                                        dozeStatus = doze.copy(deepSleepEnabled = checked).also {
                                            toolsViewModel.updateDoze(it)
                                        }
                                        scope.launch {
                                            dozeMutex.withLock {
                                                DarkniusToolsRepository.dozeSetDeepSleep(
                                                    enabled = checked,
                                                    delaySecs = delaySecs
                                                ).fold(
                                                    onSuccess = {
                                                        dozeStatus = it
                                                        toolsViewModel.updateDoze(it)
                                                    },
                                                    onFailure = { err ->
                                                        if (prev != null) {
                                                            dozeStatus = prev
                                                            toolsViewModel.updateDoze(prev)
                                                        }
                                                        snackbarHostState.showSnackbar(
                                                            err.message ?: context.getString(R.string.tools_status_unknown)
                                                        )
                                                    }
                                                )
                                            }
                                        }
                                    }
                                )
                            },
                            {
                                ExpressiveDropdownItem(
                                    icon = Icons.Rounded.Schedule,
                                    title = stringResource(R.string.doze_delay_title),
                                    summary = stringResource(R.string.doze_delay_summary),
                                    items = delayLabels,
                                    selectedIndex = selectedDelayIdx,
                                    onItemSelected = { idx ->
                                        val sec = delayOptionsSec.getOrNull(idx) ?: return@ExpressiveDropdownItem
                                        if (sec == doze.screenOffDelaySecs) return@ExpressiveDropdownItem
                                        val prev = dozeStatus
                                        val deepSleep = doze.deepSleepEnabled
                                        dozeStatus = doze.copy(screenOffDelaySecs = sec).also {
                                            toolsViewModel.updateDoze(it)
                                        }
                                        scope.launch {
                                            dozeMutex.withLock {
                                                DarkniusToolsRepository.dozeSetDeepSleep(
                                                    enabled = deepSleep,
                                                    delaySecs = sec
                                                ).fold(
                                                    onSuccess = {
                                                        dozeStatus = it
                                                        toolsViewModel.updateDoze(it)
                                                    },
                                                    onFailure = { err ->
                                                        if (prev != null) {
                                                            dozeStatus = prev
                                                            toolsViewModel.updateDoze(prev)
                                                        }
                                                        snackbarHostState.showSnackbar(
                                                            err.message ?: context.getString(R.string.tools_status_unknown)
                                                        )
                                                    }
                                                )
                                            }
                                        }
                                    }
                                )
                            }
                        )
                    )

                    Spacer(modifier = Modifier.height(10.dp))

                    Surface(
                        shape = azShape(22.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                text = stringResource(R.string.doze_overlays_title),
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                text = if (doze.patchedOverlays.isNotEmpty()) {
                                    doze.patchedOverlays.joinToString("\n")
                                } else {
                                    stringResource(R.string.doze_overlays_none)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )
                            OutlinedButton(
                                onClick = {
                                    if (isReplayingOverlay) return@OutlinedButton
                                    scope.launch {
                                        isReplayingOverlay = true
                                        dozeMutex.withLock {
                                            DarkniusToolsRepository.dozeReplayOverlay().fold(
                                                onSuccess = { updated ->
                                                    dozeStatus = updated
                                                    toolsViewModel.updateDoze(updated)
                                                    if (updated.patchedCount > 0) {
                                                        RebootManager.markRebootRequired("tools_doze_overlay")
                                                    }
                                                    snackbarHostState.showSnackbar(
                                                        context.getString(
                                                            R.string.doze_replayed_snackbar,
                                                            updated.patchedCount
                                                        )
                                                    )
                                                },
                                                onFailure = { err ->
                                                    snackbarHostState.showSnackbar(
                                                        err.message ?: context.getString(R.string.tools_status_unknown)
                                                    )
                                                }
                                            )
                                        }
                                        isReplayingOverlay = false
                                    }
                                },
                                enabled = !isReplayingOverlay,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Refresh,
                                    contentDescription = null,
                                    modifier = Modifier.size(18.dp)
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                Text(stringResource(R.string.doze_replay_overlay))
                            }
                        }
                    }
                }
            }
            }
        }
    }

    val excludedSet by remember(cleanerStatus) {
        derivedStateOf { cleanerStatus?.excludedPackages?.toSet() ?: emptySet() }
    }
    val filteredSheetApps by remember(installedApps, excludedSearch, excludedSet) {
        derivedStateOf {
            val q = excludedSearch.trim().lowercase(Locale.getDefault())
            installedApps.filter { app ->
                q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { excludedSet.contains(it.packageName) }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    AZenithSheetContent(
        show = showExcludedSheet,
        onDismiss = { showExcludedSheet = false },
        title = stringResource(R.string.cleaner_excluded_title),
        subtitle = stringResource(R.string.cleaner_excluded_sheet_subtitle),
        content = { _ ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                ToolSearchField(
                    query = excludedSearch,
                    onQueryChange = { excludedSearch = it },
                    placeholder = stringResource(R.string.tools_search_apps_hint)
                )

                if (filteredSheetApps.isEmpty()) {
                    ToolEmptyState(
                        message = stringResource(R.string.cleaner_excluded_empty),
                        actionLabel = if (excludedSearch.isNotBlank()) {
                            stringResource(R.string.tools_empty_clear_filters)
                        } else null,
                        onAction = if (excludedSearch.isNotBlank()) {
                            { excludedSearch = "" }
                        } else null
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 420.dp),
                        contentPadding = PaddingValues(bottom = 16.dp)
                    ) {
                        itemsIndexed(
                            items = filteredSheetApps,
                            key = { _, app -> app.packageName }
                        ) { index, app ->
                            val isExcluded = excludedSet.contains(app.packageName)
                            val shape = when {
                                filteredSheetApps.size == 1 -> azShape(24.dp)
                                index == 0 -> topShape(cornerMul)
                                index == filteredSheetApps.lastIndex -> bottomShape(cornerMul)
                                else -> middleShape(cornerMul)
                            }
                            val toggleExcluded: () -> Unit = {
                                val prev = cleanerStatus
                                if (prev != null) {
                                    val updatedPkgs = if (prev.excludedPackages.contains(app.packageName)) {
                                        prev.excludedPackages - app.packageName
                                    } else {
                                        prev.excludedPackages + app.packageName
                                    }
                                    cleanerStatus = prev.copy(excludedPackages = updatedPkgs).also {
                                        toolsViewModel.updateCleaner(it)
                                    }
                                }
                                scope.launch {
                                    cleanerMutex.withLock {
                                        DarkniusToolsRepository.cleanerExcludeToggle(app.packageName).fold(
                                            onSuccess = {
                                                cleanerStatus = it
                                                toolsViewModel.updateCleaner(it)
                                            },
                                            onFailure = { err ->
                                                if (prev != null) {
                                                    cleanerStatus = prev
                                                    toolsViewModel.updateCleaner(prev)
                                                }
                                                snackbarHostState.showSnackbar(
                                                    err.message ?: context.getString(R.string.tools_status_unknown)
                                                )
                                            }
                                        )
                                    }
                                }
                            }
                            Surface(
                                modifier = Modifier
                                    .animateItem(
                                        fadeInSpec = motionScheme.defaultEffectsSpec(),
                                        fadeOutSpec = motionScheme.defaultEffectsSpec(),
                                        placementSpec = motionScheme.defaultSpatialSpec()
                                    )
                                    .fillMaxWidth()
                                    .padding(bottom = 2.dp)
                                    .clip(shape),
                                shape = shape,
                                color = colorScheme.surfaceContainerHigh
                            ) {
                                ExpressiveListItem(
                                    onClick = toggleExcluded,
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
                                        Switch(
                                            checked = isExcluded,
                                            onCheckedChange = { toggleExcluded() }
                                        )
                                    }
                                )
                            }
                        }
                    }
                }
            }
        }
    )
}

private fun dozeDelayLabel(context: Context, seconds: Long): String {
    return when (seconds) {
        10L -> context.getString(R.string.doze_delay_10s)
        30L -> context.getString(R.string.doze_delay_30s)
        60L -> context.getString(R.string.doze_delay_60s)
        120L -> context.getString(R.string.doze_delay_120s)
        300L -> context.getString(R.string.doze_delay_300s)
        600L -> context.getString(R.string.doze_delay_600s)
        1800L -> context.getString(R.string.doze_delay_1800s)
        3600L -> context.getString(R.string.doze_delay_3600s)
        else -> context.getString(R.string.doze_delay_custom, seconds)
    }
}
