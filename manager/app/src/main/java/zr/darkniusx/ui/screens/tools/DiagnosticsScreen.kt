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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.DeveloperBoard
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Extension
import androidx.compose.material.icons.rounded.Hub
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Thermostat
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import kotlinx.coroutines.launch
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DiagnosticsReport
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.SkeletonSettingsList
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.navigation.rememberScopedStoreOwner
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolBadgePill
import zr.darkniusx.ui.screens.ToolErrorCard
import zr.darkniusx.ui.screens.ToolSectionTitle
import zr.darkniusx.ui.screens.ToolSubTopAppBar
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.viewmodel.ToolsViewModel

@Composable
fun DiagnosticsScreen(
    navController: NavController,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val context = LocalContext.current
    val listState = rememberLazyListState()
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val colorScheme = MaterialTheme.colorScheme

    var report by remember { mutableStateOf(toolsViewModel.diagnosticsReport) }
    val hasCached = remember { report != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var isRefreshing by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    suspend fun runChecks(initial: Boolean) {
        if (initial) isLoading = true else isRefreshing = true
        errorMsg = null
        DarkniusToolsRepository.diagnosticsStatus().fold(
            onSuccess = { fresh ->
                report = fresh
                toolsViewModel.updateDiagnostics(fresh)
            },
            onFailure = { err ->
                errorMsg = err.message ?: context.getString(R.string.tools_status_unknown)
            }
        )
        isLoading = false
        isRefreshing = false
    }

    LaunchedEffect(Unit) {
        runChecks(initial = !hasCached)
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState
    )

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.diag_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        enabled = !isRefreshing && !isLoading,
                        onClick = { scope.launch { runChecks(initial = false) } }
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_diagnostics"),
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
                        text = stringResource(R.string.diag_loading),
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
                        onRetry = { scope.launch { runChecks(initial = true) } }
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                }
            }

            val current = report ?: return@LazyColumn

            item {
                DiagnosticsSummaryBanner(report = current)
            }

            item {
                ToolSectionTitle(stringResource(R.string.diag_section_daemons))
                val daemons = current.daemons
                val tcRunning = daemons.thermalcore.running
                val tcEnabled = daemons.thermalcore.enabled ?: false
                val tcSummary = when {
                    tcRunning -> stringResource(R.string.diag_pids_format, daemons.thermalcore.pids.joinToString(", "))
                    !tcEnabled -> stringResource(R.string.diag_disabled_in_config)
                    current.thermalSafety.engaged -> stringResource(R.string.diag_paused_by_thermal_killer)
                    else -> stringResource(R.string.diag_not_running)
                }
                val ipcReady = daemons.binderIpc.daemonRegistered && daemons.binderIpc.sysdaemonRegistered
                val ipcSummary = stringResource(
                    R.string.diag_ipc_summary,
                    stringResource(if (daemons.binderIpc.daemonRegistered) R.string.diag_state_ok else R.string.diag_state_missing),
                    stringResource(if (daemons.binderIpc.sysdaemonRegistered) R.string.diag_state_ok else R.string.diag_state_missing)
                )

                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Memory) },
                                headlineContent = { Text(daemons.service.name) },
                                supportingContent = {
                                    Text(
                                        if (daemons.service.running) {
                                            stringResource(R.string.diag_pids_format, daemons.service.pids.joinToString(", "))
                                        } else {
                                            stringResource(R.string.diag_not_running)
                                        }
                                    )
                                },
                                trailingContent = {
                                    ToolBadgePill(
                                        text = stringResource(
                                            if (daemons.service.running) R.string.diag_state_running else R.string.diag_state_stopped
                                        ),
                                        color = if (daemons.service.running) colorScheme.primary else colorScheme.error
                                    )
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.DeveloperBoard) },
                                headlineContent = { Text(daemons.appmonitoring.name) },
                                supportingContent = {
                                    Text(
                                        if (daemons.appmonitoring.running) {
                                            stringResource(R.string.diag_pids_format, daemons.appmonitoring.pids.joinToString(", "))
                                        } else {
                                            stringResource(R.string.diag_not_running)
                                        }
                                    )
                                },
                                trailingContent = {
                                    ToolBadgePill(
                                        text = stringResource(
                                            if (daemons.appmonitoring.running) R.string.diag_state_running else R.string.diag_state_stopped
                                        ),
                                        color = if (daemons.appmonitoring.running) colorScheme.primary else colorScheme.error
                                    )
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Thermostat) },
                                headlineContent = { Text(stringResource(R.string.thermalcore_service)) },
                                supportingContent = { Text(tcSummary) },
                                trailingContent = {
                                    val (labelRes, color) = when {
                                        tcRunning -> R.string.diag_state_running to colorScheme.primary
                                        !tcEnabled || current.thermalSafety.engaged -> R.string.diag_state_paused to colorScheme.outline
                                        else -> R.string.diag_state_stopped to colorScheme.tertiary
                                    }
                                    ToolBadgePill(text = stringResource(labelRes), color = color)
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Hub) },
                                headlineContent = { Text(stringResource(R.string.diag_binder_ipc_title)) },
                                supportingContent = { Text(ipcSummary) },
                                trailingContent = {
                                    ToolBadgePill(
                                        text = stringResource(if (ipcReady) R.string.diag_state_ok else R.string.diag_state_warning),
                                        color = if (ipcReady) colorScheme.primary else colorScheme.tertiary
                                    )
                                }
                            )
                        }
                    )
                )
            }

            item {
                ToolSectionTitle(stringResource(R.string.diag_section_conflicts))
                val conflicts = current.conflicts
                val azenithSummary = when {
                    conflicts.azenithActive -> stringResource(R.string.diag_azenith_conflict_active)
                    conflicts.azenithInstalled -> stringResource(R.string.diag_azenith_conflict_disabled)
                    else -> stringResource(R.string.diag_azenith_not_installed)
                }
                val optSummary = when {
                    conflicts.optimizerActive -> stringResource(R.string.diag_optimizer_active)
                    conflicts.optimizerInstalled -> stringResource(R.string.diag_optimizer_disabled)
                    else -> stringResource(R.string.diag_optimizer_not_installed)
                }

                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Extension) },
                                headlineContent = { Text(stringResource(R.string.diag_azenith_check_title)) },
                                supportingContent = { Text(azenithSummary) },
                                trailingContent = {
                                    val (labelRes, color) = when {
                                        conflicts.azenithActive -> R.string.diag_state_conflict to colorScheme.error
                                        conflicts.azenithInstalled -> R.string.diag_state_disabled to colorScheme.outline
                                        else -> R.string.diag_state_clear to colorScheme.primary
                                    }
                                    ToolBadgePill(text = stringResource(labelRes), color = color)
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Extension) },
                                headlineContent = { Text(stringResource(R.string.diag_optimizer_check_title)) },
                                supportingContent = { Text(optSummary) },
                                trailingContent = {
                                    ToolBadgePill(
                                        text = stringResource(
                                            if (conflicts.optimizerActive) R.string.diag_state_compatible else R.string.diag_state_absent
                                        ),
                                        color = if (conflicts.optimizerActive) colorScheme.primary else colorScheme.outline
                                    )
                                }
                            )
                        }
                    )
                )
            }

            item {
                ToolSectionTitle(stringResource(R.string.diag_section_zygisk))
                val spoof = current.spoof
                val zygisk = spoof.zygisk
                val providerLabel = DarkniusToolsRepository.formatZygiskProviderName(zygisk.provider)
                val zygiskSummary = when {
                    !zygisk.detected -> stringResource(R.string.diag_zygisk_not_detected)
                    !zygisk.moduleInstalled -> stringResource(R.string.diag_zygisk_lib_missing, providerLabel)
                    zygisk.rebootRequired -> stringResource(R.string.diag_zygisk_reboot_needed, providerLabel)
                    else -> stringResource(R.string.diag_zygisk_ready_detail, providerLabel, spoof.spoofedAppCount)
                }
                val (zygiskBadgeRes, zygiskColor) = when {
                    zygisk.detected && zygisk.moduleLoaded -> R.string.diag_state_ready to colorScheme.primary
                    zygisk.rebootRequired -> R.string.diag_state_reboot to colorScheme.tertiary
                    spoof.experimentalEnabled -> R.string.diag_state_warning to colorScheme.error
                    else -> R.string.diag_state_inactive to colorScheme.outline
                }

                ExpressiveList(
                    content = listOf {
                        ExpressiveListItem(
                            onClick = if (spoof.experimentalEnabled) {
                                { navController.navigate("tools/spoof") }
                            } else null,
                            leadingContent = { LeadingIcon(icon = Icons.Rounded.Devices) },
                            headlineContent = { Text(stringResource(R.string.exp_game_spoofer_title)) },
                            supportingContent = { Text(zygiskSummary) },
                            trailingContent = {
                                ToolBadgePill(text = stringResource(zygiskBadgeRes), color = zygiskColor)
                            }
                        )
                    }
                )
            }

            item {
                ToolSectionTitle(stringResource(R.string.diag_section_thermal_safety))
                val ts = current.thermalSafety
                val batterySummary = ts.batteryTempC?.let {
                    stringResource(R.string.diag_thermal_battery_summary, it, ts.safetyTempC, ts.cutoffEventCount)
                } ?: stringResource(R.string.diag_thermal_battery_na, ts.safetyTempC, ts.cutoffEventCount)
                val (safetyBadgeRes, safetyColor) = when {
                    ts.safetyTripped -> R.string.thermal_status_safety_cutoff to colorScheme.error
                    !ts.safetyEnabled -> R.string.diag_state_disabled to colorScheme.error
                    else -> R.string.diag_state_protected to colorScheme.primary
                }

                ExpressiveList(
                    content = buildList {
                        add {
                            ExpressiveListItem(
                                onClick = if (ts.experimentalEnabled) {
                                    { navController.navigate("tools/thermal") }
                                } else null,
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Shield) },
                                headlineContent = { Text(stringResource(R.string.thermal_safety_title)) },
                                supportingContent = { Text(batterySummary) },
                                trailingContent = {
                                    ToolBadgePill(text = stringResource(safetyBadgeRes), color = safetyColor)
                                }
                            )
                        }
                        if (ts.protectedZones.isEmpty()) {
                            add {
                                ExpressiveListItem(
                                    leadingContent = { LeadingIcon(icon = Icons.Rounded.Thermostat) },
                                    headlineContent = { Text(stringResource(R.string.diag_protected_zones_title)) },
                                    supportingContent = { Text(stringResource(R.string.diag_protected_zones_empty)) }
                                )
                            }
                        } else {
                            ts.protectedZones.forEach { zone ->
                                add {
                                    ExpressiveListItem(
                                        leadingContent = { LeadingIcon(icon = Icons.Rounded.Thermostat) },
                                        headlineContent = {
                                            Text(
                                                text = zone.zoneType,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        },
                                        supportingContent = { Text(zone.name) },
                                        trailingContent = {
                                            val tempLabel = zone.tempC?.let {
                                                stringResource(R.string.thermal_telemetry_temp_c, it)
                                            } ?: stringResource(R.string.thermal_telemetry_na)
                                            ToolBadgePill(text = tempLabel, color = colorScheme.primary)
                                        }
                                    )
                                }
                            }
                        }
                    }
                )
            }

            item {
                ToolSectionTitle(stringResource(R.string.diag_section_configs))
                val cfgs = current.configs
                ExpressiveList(
                    content = listOf {
                        ExpressiveListItem(
                            leadingContent = { LeadingIcon(icon = Icons.Rounded.Description) },
                            headlineContent = { Text(stringResource(R.string.diag_configs_title)) },
                            supportingContent = {
                                Text(
                                    stringResource(
                                        R.string.diag_configs_summary,
                                        cfgs.presentCount,
                                        cfgs.totalChecked,
                                        cfgs.corruptCount
                                    )
                                )
                            },
                            trailingContent = {
                                ToolBadgePill(
                                    text = stringResource(
                                        if (cfgs.corruptCount == 0) R.string.diag_state_ok else R.string.diag_state_error
                                    ),
                                    color = if (cfgs.corruptCount == 0) colorScheme.primary else colorScheme.error
                                )
                            }
                        )
                    }
                )
            }
        }
    }
}

@Composable
private fun DiagnosticsSummaryBanner(report: DiagnosticsReport) {
    val colorScheme = MaterialTheme.colorScheme
    val (containerColor, contentColor, icon, titleRes) = when (report.overallStatus) {
        "degraded" -> QuadStyle(
            colorScheme.errorContainer,
            colorScheme.onErrorContainer,
            Icons.Rounded.ErrorOutline,
            R.string.diag_overall_degraded
        )
        "warning" -> QuadStyle(
            colorScheme.tertiaryContainer,
            colorScheme.onTertiaryContainer,
            Icons.Rounded.WarningAmber,
            R.string.diag_overall_warning
        )
        else -> QuadStyle(
            colorScheme.primaryContainer,
            colorScheme.onPrimaryContainer,
            Icons.Rounded.CheckCircle,
            R.string.diag_overall_healthy
        )
    }

    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = containerColor,
        contentColor = contentColor
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    modifier = Modifier.size(24.dp)
                )
                Text(
                    text = stringResource(titleRes),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
            }

            if (report.warnings.isEmpty()) {
                Text(
                    text = stringResource(R.string.diag_overall_healthy_desc),
                    style = MaterialTheme.typography.bodySmall
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    report.warnings.forEach { warning ->
                        Text(
                            text = "• $warning",
                            style = MaterialTheme.typography.bodySmall
                        )
                    }
                }
            }
        }
    }
}

private data class QuadStyle(
    val containerColor: Color,
    val contentColor: Color,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
    val titleRes: Int
)
