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
import androidx.compose.animation.AnimatedVisibility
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
import androidx.compose.material.icons.rounded.BugReport
import androidx.compose.material.icons.rounded.DeveloperBoard
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.PowerSettingsNew
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Restore
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Thermostat
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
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
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.data.ThermalStatus
import zr.darkniusx.ui.component.ExpressiveDropdownItem
import zr.darkniusx.ui.component.ExpressiveInfoCard
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.ExpressiveRadioItem
import zr.darkniusx.ui.component.ExpressiveSwitchItem
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.PackageIconImage
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.SkeletonSettingsList
import zr.darkniusx.ui.component.ZenithSlider
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.bottomShape
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.component.middleShape
import zr.darkniusx.ui.component.topShape
import zr.darkniusx.ui.navigation.rememberScopedStoreOwner
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolBadgePill
import zr.darkniusx.ui.screens.ToolEmptyState
import zr.darkniusx.ui.screens.ToolErrorCard
import zr.darkniusx.ui.screens.ToolSearchField
import zr.darkniusx.ui.screens.ToolSectionTitle
import zr.darkniusx.ui.screens.ToolSubTopAppBar
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.viewmodel.ToolsViewModel
import java.util.Locale
import kotlin.math.roundToInt

private const val THERMAL_POLL_INTERVAL_MS = 3_000L
private const val SAFETY_HYSTERESIS_C = 3
private const val SPOOF_TEMP_MIN = 20
private const val SPOOF_TEMP_MAX = 40
private const val SPOOF_TEMP_STEPS = SPOOF_TEMP_MAX - SPOOF_TEMP_MIN - 1
private const val SAFETY_TEMP_MIN = 40
private const val SAFETY_TEMP_MAX = 55
private const val SAFETY_TEMP_STEPS = SAFETY_TEMP_MAX - SAFETY_TEMP_MIN - 1

private enum class ThermalAppFilter {
    ALL,
    GAMES,
    ACTIVE
}

@Composable
fun ThermalKillerScreen(
    navController: NavController,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val listState = rememberLazyListState()
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val colorScheme = MaterialTheme.colorScheme
    val motionScheme = MaterialTheme.motionScheme
    val cornerMul = currentPersonalization().cornerMultiplier

    var status by remember { mutableStateOf(toolsViewModel.thermalStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }
    val hasCached = remember { status != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var hasCompletedInitialLoad by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var isRestoring by remember { mutableStateOf(false) }
    var activeMutations by remember { mutableIntStateOf(0) }
    val mutationMutex = remember { Mutex() }

    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(ThermalAppFilter.ALL) }
    var showStaticConfirm by remember { mutableStateOf(false) }
    var showDisableSafetyConfirm by remember { mutableStateOf(false) }
    var spoofTempDraft by remember { mutableStateOf<Float?>(null) }
    var safetyTempDraft by remember { mutableStateOf<Float?>(null) }

    var isResumed by remember {
        mutableStateOf(lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED))
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> isResumed = true
                Lifecycle.Event.ON_PAUSE -> isResumed = false
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        coroutineScope {
            val statusDef = async(Dispatchers.IO) {
                mutationMutex.withLock { DarkniusToolsRepository.thermalStatus() }
            }
            val appsDef = async(Dispatchers.IO) { toolsViewModel.ensureInstalledApps(context) }
            val statusRes = statusDef.await()
            val apps = appsDef.await()
            installedApps = apps
            statusRes.fold(
                onSuccess = {
                    if (activeMutations == 0) {
                        status = it
                        toolsViewModel.updateThermal(it)
                    }
                },
                onFailure = { errorMsg = it.message ?: context.getString(R.string.tools_status_unknown) }
            )
        }
        isLoading = false
        hasCompletedInitialLoad = true
    }

    LaunchedEffect(Unit) {
        loadData(initial = !hasCached)
    }

    // Poll telemetry every 3 s only while resumed; skip updates if a user mutation is active.
    LaunchedEffect(isResumed, hasCompletedInitialLoad) {
        if (!isResumed || !hasCompletedInitialLoad) return@LaunchedEffect
        suspend fun pollOnce() {
            if (activeMutations > 0 || !mutationMutex.tryLock()) return
            try {
                if (activeMutations == 0) {
                    val res = withContext(Dispatchers.IO) { DarkniusToolsRepository.thermalStatus() }
                    res.onSuccess { updated ->
                        if (activeMutations == 0) {
                            status = updated
                            toolsViewModel.updateThermal(updated)
                            errorMsg = null
                        }
                    }
                }
            } finally {
                mutationMutex.unlock()
            }
        }
        while (true) {
            delay(THERMAL_POLL_INTERVAL_MS)
            pollOnce()
        }
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState
    )

    val selectedPackages by remember(status) {
        derivedStateOf { status?.config?.packages?.toSet() ?: emptySet() }
    }

    val eligibleApps by remember(installedApps) {
        derivedStateOf {
            installedApps.filter { app ->
                !DarkniusToolsRepository.isSpoofProtectedPackage(app.packageName, app.uid)
            }
        }
    }

    val filteredApps by remember(eligibleApps, searchQuery, activeFilter, selectedPackages) {
        derivedStateOf {
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            eligibleApps.filter { app ->
                val matchesQuery = q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
                val matchesFilter = when (activeFilter) {
                    ThermalAppFilter.ALL -> true
                    ThermalAppFilter.GAMES -> app.isGame
                    ThermalAppFilter.ACTIVE -> selectedPackages.contains(app.packageName)
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { selectedPackages.contains(it.packageName) }
                    .thenByDescending { it.isGame }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun runThermalMutation(
        optimistic: ((ThermalStatus) -> ThermalStatus)? = null,
        successMessage: String? = null,
        onFinished: (() -> Unit)? = null,
        block: suspend () -> Result<ThermalStatus>
    ) {
        val prev = status
        if (optimistic != null && prev != null) {
            val next = optimistic(prev)
            status = next
            toolsViewModel.updateThermal(next)
        }
        activeMutations++
        scope.launch {
            var snackbarMessage: String? = null
            try {
                mutationMutex.withLock {
                    block().fold(
                        onSuccess = { updated ->
                            status = updated
                            toolsViewModel.updateThermal(updated)
                            errorMsg = null
                            snackbarMessage = successMessage
                        },
                        onFailure = { err ->
                            if (optimistic != null && prev != null) {
                                status = prev
                                toolsViewModel.updateThermal(prev)
                            }
                            snackbarMessage = err.message ?: context.getString(R.string.tools_status_unknown)
                        }
                    )
                }
            } finally {
                activeMutations = (activeMutations - 1).coerceAtLeast(0)
                onFinished?.invoke()
            }
            snackbarMessage?.let { msg ->
                snackbarHostState.currentSnackbarData?.dismiss()
                snackbarHostState.showSnackbar(msg)
            }
        }
    }

    fun applyMode(mode: String) {
        if (status?.config?.mode == mode) return
        runThermalMutation(
            optimistic = { cur -> cur.copy(config = cur.config.copy(mode = mode)) }
        ) { DarkniusToolsRepository.thermalSetMode(mode) }
    }

    fun applyRestore() {
        if (isRestoring) return
        isRestoring = true
        runThermalMutation(
            successMessage = context.getString(R.string.thermal_restored_snackbar),
            onFinished = { isRestoring = false }
        ) { DarkniusToolsRepository.thermalRestore() }
    }

    if (showStaticConfirm) {
        AlertDialog(
            onDismissRequest = { showStaticConfirm = false },
            title = { Text(stringResource(R.string.thermal_static_confirm_title)) },
            text = { Text(stringResource(R.string.thermal_static_confirm_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showStaticConfirm = false
                        applyMode("static")
                    }
                ) {
                    Text(stringResource(R.string.thermal_static_confirm_action))
                }
            },
            dismissButton = {
                TextButton(onClick = { showStaticConfirm = false }) {
                    Text(stringResource(R.string.dialog_cancel))
                }
            }
        )
    }

    if (showDisableSafetyConfirm) {
        AlertDialog(
            onDismissRequest = { showDisableSafetyConfirm = false },
            title = { Text(stringResource(R.string.thermal_safety_disable_confirm_title)) },
            text = { Text(stringResource(R.string.thermal_safety_disable_confirm_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDisableSafetyConfirm = false
                        runThermalMutation(
                            optimistic = { cur -> cur.copy(config = cur.config.copy(safetyEnabled = false)) }
                        ) { DarkniusToolsRepository.thermalSetSafety(false) }
                    }
                ) {
                    Text(
                        text = stringResource(R.string.thermal_safety_disable_confirm_action),
                        color = colorScheme.error
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { showDisableSafetyConfirm = false }) {
                    Text(stringResource(R.string.dialog_cancel))
                }
            }
        )
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.thermal_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_thermal"),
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
                        text = stringResource(R.string.thermal_loading),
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
                val config = current.config
                val runtime = current.runtime
                val capabilities = current.capabilities
                val vendorLabel = resolveVendorLabel(context, capabilities.vendor)

                item {
                    ThermalHeroCard(
                        status = current,
                        vendorLabel = vendorLabel,
                        activeAppLabel = runtime.activePackage?.let { pkg ->
                            toolsViewModel.cachedAppLabels[pkg] ?: pkg
                        },
                        isRestoring = isRestoring,
                        onRestoreClick = { applyRestore() }
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.thermal_section_mode))
                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveRadioItem(
                                    title = stringResource(R.string.thermal_mode_off),
                                    summary = stringResource(R.string.thermal_mode_off_desc),
                                    selected = config.mode == "off",
                                    onClick = { applyMode("off") }
                                )
                            },
                            {
                                ExpressiveRadioItem(
                                    title = stringResource(R.string.thermal_mode_auto),
                                    summary = stringResource(R.string.thermal_mode_auto_desc),
                                    selected = config.mode == "auto",
                                    onClick = { applyMode("auto") }
                                )
                            },
                            {
                                ExpressiveRadioItem(
                                    title = stringResource(R.string.thermal_mode_static),
                                    summary = stringResource(R.string.thermal_mode_static_desc),
                                    selected = config.mode == "static",
                                    onClick = {
                                        if (config.mode != "static") {
                                            showStaticConfirm = true
                                        }
                                    }
                                )
                            }
                        )
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.thermal_section_controls))
                    val zoneOptions = listOf(
                        "off" to stringResource(R.string.thermal_zone_action_off),
                        "disable" to stringResource(R.string.thermal_zone_action_disable),
                        "spoof" to stringResource(R.string.thermal_zone_action_spoof)
                    )
                    val displayedSpoofTemp = spoofTempDraft ?: config.spoofTempC.toFloat()

                    Surface(
                        shape = azShape(22.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                LeadingIcon(
                                    icon = Icons.Rounded.Thermostat,
                                    contentDescription = stringResource(R.string.thermal_zone_action_title)
                                )
                                Text(
                                    text = stringResource(R.string.thermal_zone_action_title),
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }

                            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                                zoneOptions.forEachIndexed { index, (actionKey, label) ->
                                    val segmentEnabled = actionKey != "spoof" ||
                                        capabilities.spoofSupported ||
                                        config.zoneAction == "spoof"
                                    SegmentedButton(
                                        selected = config.zoneAction == actionKey,
                                        enabled = segmentEnabled,
                                        onClick = {
                                            if (config.zoneAction != actionKey) {
                                                val spoofTempArg = if (actionKey == "spoof") {
                                                    config.spoofTempC.coerceIn(SPOOF_TEMP_MIN, SPOOF_TEMP_MAX)
                                                } else {
                                                    null
                                                }
                                                runThermalMutation(
                                                    optimistic = { cur ->
                                                        cur.copy(config = cur.config.copy(zoneAction = actionKey))
                                                    }
                                                ) {
                                                    DarkniusToolsRepository.thermalSetZoneAction(actionKey, spoofTempArg)
                                                }
                                            }
                                        },
                                        shape = SegmentedButtonDefaults.itemShape(
                                            index = index,
                                            count = zoneOptions.size
                                        ),
                                        icon = {},
                                        label = {
                                            Text(
                                                text = label,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                    )
                                }
                            }

                            val zoneDescRes = when (config.zoneAction) {
                                "off" -> R.string.thermal_zone_action_off_desc
                                "spoof" -> R.string.thermal_zone_action_spoof_desc
                                else -> R.string.thermal_zone_action_disable_desc
                            }
                            Text(
                                text = stringResource(zoneDescRes),
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )

                            if (!capabilities.spoofSupported) {
                                Text(
                                    text = stringResource(R.string.thermal_spoof_unsupported),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = if (config.zoneAction == "spoof") colorScheme.error else colorScheme.onSurfaceVariant
                                )
                            }

                            AnimatedVisibility(visible = config.zoneAction == "spoof") {
                                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                    Text(
                                        text = stringResource(
                                            R.string.thermal_spoof_temp_label,
                                            displayedSpoofTemp.roundToInt().coerceIn(SPOOF_TEMP_MIN, SPOOF_TEMP_MAX)
                                        ),
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                    Text(
                                        text = stringResource(R.string.thermal_spoof_temp_desc),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colorScheme.onSurfaceVariant
                                    )
                                    ZenithSlider(
                                        value = displayedSpoofTemp.coerceIn(
                                            SPOOF_TEMP_MIN.toFloat(),
                                            SPOOF_TEMP_MAX.toFloat()
                                        ),
                                        onValueChange = { raw -> spoofTempDraft = raw },
                                        onValueChangeFinished = {
                                            val latest = status
                                            val target = (spoofTempDraft ?: latest?.config?.spoofTempC?.toFloat() ?: return@ZenithSlider)
                                                .roundToInt()
                                                .coerceIn(SPOOF_TEMP_MIN, SPOOF_TEMP_MAX)
                                            spoofTempDraft = null
                                            if (latest != null && target != latest.config.spoofTempC) {
                                                runThermalMutation(
                                                    optimistic = { cur ->
                                                        cur.copy(config = cur.config.copy(spoofTempC = target))
                                                    }
                                                ) {
                                                    DarkniusToolsRepository.thermalSetZoneAction(
                                                        latest.config.zoneAction,
                                                        target
                                                    )
                                                }
                                            }
                                        },
                                        valueRange = SPOOF_TEMP_MIN.toFloat()..SPOOF_TEMP_MAX.toFloat(),
                                        steps = SPOOF_TEMP_STEPS,
                                        enabled = capabilities.spoofSupported
                                    )
                                }
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(10.dp))

                    val defaultPolicyLabel = stringResource(R.string.thermal_policy_default)
                    val policyOptions = remember(capabilities.availablePolicies, config.policy) {
                        buildList {
                            add("default")
                            capabilities.availablePolicies.forEach { raw ->
                                val trimmed = raw.trim()
                                if (trimmed.isNotEmpty() && trimmed != "default" && !contains(trimmed)) {
                                    add(trimmed)
                                }
                            }
                            val activePolicy = config.policy.trim()
                            if (activePolicy.isNotEmpty() && !contains(activePolicy)) {
                                add(activePolicy)
                            }
                        }
                    }
                    val policyLabels = remember(policyOptions, defaultPolicyLabel) {
                        policyOptions.map { option ->
                            if (option == "default") defaultPolicyLabel else option
                        }
                    }
                    val selectedPolicyIndex = policyOptions.indexOf(config.policy).coerceAtLeast(0)

                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.PowerSettingsNew,
                                    title = stringResource(R.string.thermal_stop_services_title),
                                    summary = stringResource(R.string.thermal_stop_services_desc),
                                    checked = config.stopServices,
                                    onCheckedChange = { enabled ->
                                        runThermalMutation(
                                            optimistic = { cur ->
                                                cur.copy(config = cur.config.copy(stopServices = enabled))
                                            }
                                        ) { DarkniusToolsRepository.thermalSetStopServices(enabled) }
                                    }
                                )
                            },
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.DeveloperBoard,
                                    title = stringResource(R.string.thermal_soc_unlock_title),
                                    summary = stringResource(R.string.thermal_soc_unlock_desc, vendorLabel),
                                    checked = config.socUnlock,
                                    onCheckedChange = { enabled ->
                                        runThermalMutation(
                                            optimistic = { cur ->
                                                cur.copy(config = cur.config.copy(socUnlock = enabled))
                                            }
                                        ) { DarkniusToolsRepository.thermalSetSocUnlock(enabled) }
                                    }
                                )
                            },
                            {
                                ExpressiveDropdownItem(
                                    icon = Icons.Rounded.Tune,
                                    title = stringResource(R.string.thermal_policy_title),
                                    summary = stringResource(R.string.thermal_policy_desc),
                                    items = policyLabels,
                                    enabled = policyOptions.size > 1,
                                    selectedIndex = selectedPolicyIndex,
                                    onItemSelected = { index ->
                                        val selectedPolicy = policyOptions.getOrNull(index) ?: return@ExpressiveDropdownItem
                                        if (selectedPolicy != status?.config?.policy) {
                                            runThermalMutation(
                                                optimistic = { cur ->
                                                    cur.copy(config = cur.config.copy(policy = selectedPolicy))
                                                }
                                            ) { DarkniusToolsRepository.thermalSetPolicy(selectedPolicy) }
                                        }
                                    }
                                )
                            },
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.BugReport,
                                    title = stringResource(R.string.thermal_kernel_panic_title),
                                    summary = stringResource(R.string.thermal_kernel_panic_desc),
                                    checked = config.disableKernelPanic,
                                    enabled = capabilities.hasKernelPanicNodes || config.disableKernelPanic,
                                    onCheckedChange = { enabled ->
                                        runThermalMutation(
                                            optimistic = { cur ->
                                                cur.copy(config = cur.config.copy(disableKernelPanic = enabled))
                                            }
                                        ) { DarkniusToolsRepository.thermalSetKernelPanic(enabled) }
                                    }
                                )
                            }
                        )
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.thermal_section_safety))
                    val displayedSafetyTemp = safetyTempDraft ?: config.safetyTempC.toFloat()

                    ExpressiveList(
                        content = listOf(
                            {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    ExpressiveSwitchItem(
                                        icon = Icons.Rounded.Shield,
                                        title = stringResource(R.string.thermal_safety_title),
                                        summary = stringResource(R.string.thermal_safety_desc),
                                        checked = config.safetyEnabled,
                                        onCheckedChange = { enabled ->
                                            if (!enabled && status?.config?.safetyEnabled == true) {
                                                showDisableSafetyConfirm = true
                                            } else if (enabled) {
                                                val tempArg = status?.config?.safetyTempC
                                                    ?.coerceIn(SAFETY_TEMP_MIN, SAFETY_TEMP_MAX)
                                                runThermalMutation(
                                                    optimistic = { cur ->
                                                        cur.copy(config = cur.config.copy(safetyEnabled = true))
                                                    }
                                                ) { DarkniusToolsRepository.thermalSetSafety(true, tempArg) }
                                            }
                                        }
                                    )
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
                                        verticalArrangement = Arrangement.spacedBy(4.dp)
                                    ) {
                                        Text(
                                            text = stringResource(
                                                R.string.thermal_safety_temp_label,
                                                displayedSafetyTemp.roundToInt().coerceIn(SAFETY_TEMP_MIN, SAFETY_TEMP_MAX)
                                            ),
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.SemiBold,
                                            color = if (config.safetyEnabled) colorScheme.onSurface
                                            else colorScheme.onSurfaceVariant
                                        )
                                        Text(
                                            text = stringResource(R.string.thermal_safety_temp_desc),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = colorScheme.onSurfaceVariant
                                        )
                                        ZenithSlider(
                                            value = displayedSafetyTemp.coerceIn(
                                                SAFETY_TEMP_MIN.toFloat(),
                                                SAFETY_TEMP_MAX.toFloat()
                                            ),
                                            onValueChange = { raw -> safetyTempDraft = raw },
                                            onValueChangeFinished = {
                                                val latest = status
                                                val target = (safetyTempDraft ?: latest?.config?.safetyTempC?.toFloat() ?: return@ZenithSlider)
                                                    .roundToInt()
                                                    .coerceIn(SAFETY_TEMP_MIN, SAFETY_TEMP_MAX)
                                                safetyTempDraft = null
                                                if (latest != null && target != latest.config.safetyTempC) {
                                                    runThermalMutation(
                                                        optimistic = { cur ->
                                                            cur.copy(config = cur.config.copy(safetyTempC = target))
                                                        }
                                                    ) {
                                                        DarkniusToolsRepository.thermalSetSafety(
                                                            latest.config.safetyEnabled,
                                                            target
                                                        )
                                                    }
                                                }
                                            },
                                            valueRange = SAFETY_TEMP_MIN.toFloat()..SAFETY_TEMP_MAX.toFloat(),
                                            steps = SAFETY_TEMP_STEPS,
                                            enabled = config.safetyEnabled,
                                            accent = if (config.safetyEnabled) colorScheme.error else colorScheme.outline
                                        )
                                    }
                                }
                            }
                        )
                    )

                    Spacer(modifier = Modifier.height(10.dp))

                    val cutoffHistory = current.cutoffHistory
                    val historyDateFmt = remember {
                        java.text.SimpleDateFormat("MMM d, HH:mm", java.util.Locale.getDefault())
                    }
                    Surface(
                        shape = azShape(22.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    modifier = Modifier.weight(1f)
                                ) {
                                    LeadingIcon(
                                        icon = Icons.Rounded.History,
                                        contentDescription = stringResource(R.string.thermal_cutoff_history_title)
                                    )
                                    Text(
                                        text = stringResource(R.string.thermal_cutoff_history_title),
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                }
                                if (cutoffHistory.isNotEmpty()) {
                                    TextButton(
                                        onClick = {
                                            runThermalMutation(
                                                optimistic = { cur -> cur.copy(cutoffHistory = emptyList()) },
                                                successMessage = context.getString(R.string.thermal_cutoff_history_cleared)
                                            ) {
                                                DarkniusToolsRepository.thermalClearHistory()
                                            }
                                        }
                                    ) {
                                        Text(stringResource(R.string.thermal_cutoff_history_clear))
                                    }
                                }
                            }

                            if (cutoffHistory.isEmpty()) {
                                Text(
                                    text = stringResource(R.string.thermal_cutoff_history_empty),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colorScheme.onSurfaceVariant
                                )
                            } else {
                                cutoffHistory.take(8).forEach { ev ->
                                    val timeLabel = if (ev.timestampMs > 0L) {
                                        historyDateFmt.format(java.util.Date(ev.timestampMs))
                                    } else {
                                        stringResource(R.string.tools_status_unknown)
                                    }
                                    val modeLabel = when (ev.previousMode) {
                                        "auto" -> stringResource(R.string.thermal_mode_auto)
                                        "static" -> stringResource(R.string.thermal_mode_static)
                                        else -> stringResource(R.string.thermal_mode_off)
                                    }
                                    val appSuffix = ev.activePackage?.takeIf { it.isNotBlank() }?.let { pkg ->
                                        val label = installedApps.firstOrNull { it.packageName == pkg }?.label ?: pkg
                                        " | $label"
                                    }.orEmpty()
                                    Surface(
                                        shape = azShape(14.dp),
                                        color = colorScheme.surfaceContainer,
                                        modifier = Modifier.fillMaxWidth()
                                    ) {
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(horizontal = 12.dp, vertical = 10.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.SpaceBetween
                                        ) {
                                            Column(
                                                modifier = Modifier.weight(1f),
                                                verticalArrangement = Arrangement.spacedBy(2.dp)
                                            ) {
                                                Text(
                                                    text = stringResource(
                                                        R.string.thermal_cutoff_history_entry,
                                                        ev.batteryTempC,
                                                        ev.thresholdC
                                                    ),
                                                    style = MaterialTheme.typography.labelLarge,
                                                    fontWeight = FontWeight.SemiBold,
                                                    color = colorScheme.error
                                                )
                                                Text(
                                                    text = "$modeLabel$appSuffix",
                                                    style = MaterialTheme.typography.bodySmall,
                                                    color = colorScheme.onSurfaceVariant,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                            Text(
                                                text = timeLabel,
                                                style = MaterialTheme.typography.labelSmall,
                                                color = colorScheme.onSurfaceVariant
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.thermal_section_apps, selectedPackages.size))
                    ExpressiveList(
                        content = listOf {
                            ExpressiveInfoCard(
                                leadingContent = {
                                    LeadingIcon(icon = Icons.Rounded.Info, contentDescription = null)
                                },
                                supportingContent = {
                                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                        Text(
                                            text = stringResource(R.string.thermal_apps_scope_note),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = colorScheme.onSurfaceVariant
                                        )
                                        if (config.mode != "auto") {
                                            Text(
                                                text = stringResource(R.string.thermal_apps_mode_hint),
                                                style = MaterialTheme.typography.bodySmall,
                                                fontWeight = FontWeight.Medium,
                                                color = colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            )
                        }
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    ToolSearchField(
                        query = searchQuery,
                        onQueryChange = { searchQuery = it },
                        placeholder = stringResource(R.string.thermal_search_placeholder)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        FilterChip(
                            selected = activeFilter == ThermalAppFilter.ALL,
                            onClick = { activeFilter = ThermalAppFilter.ALL },
                            label = { Text(stringResource(R.string.thermal_filter_all)) }
                        )
                        FilterChip(
                            selected = activeFilter == ThermalAppFilter.GAMES,
                            onClick = { activeFilter = ThermalAppFilter.GAMES },
                            label = { Text(stringResource(R.string.thermal_filter_games)) }
                        )
                        FilterChip(
                            selected = activeFilter == ThermalAppFilter.ACTIVE,
                            onClick = { activeFilter = ThermalAppFilter.ACTIVE },
                            label = {
                                Text("${stringResource(R.string.thermal_filter_active)} (${selectedPackages.size})")
                            }
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (filteredApps.isEmpty()) {
                    item {
                        val hasFilters = searchQuery.isNotBlank() || activeFilter != ThermalAppFilter.ALL
                        ToolEmptyState(
                            message = stringResource(R.string.thermal_empty_list),
                            actionLabel = if (hasFilters) stringResource(R.string.tools_empty_clear_filters) else null,
                            onAction = if (hasFilters) {
                                {
                                    searchQuery = ""
                                    activeFilter = ThermalAppFilter.ALL
                                }
                            } else null
                        )
                    }
                } else {
                    itemsIndexed(
                        items = filteredApps,
                        key = { _, app -> app.packageName }
                    ) { index, app ->
                        val isSelected = selectedPackages.contains(app.packageName)
                        val itemShape = when {
                            filteredApps.size == 1 -> azShape(26.dp)
                            index == 0 -> topShape(cornerMul)
                            index == filteredApps.lastIndex -> bottomShape(cornerMul)
                            else -> middleShape(cornerMul)
                        }

                        val togglePackage: (Boolean) -> Unit = { enabled ->
                            val msg = context.getString(
                                if (enabled) R.string.thermal_pkg_enabled_snackbar
                                else R.string.thermal_pkg_disabled_snackbar,
                                app.label
                            )
                            runThermalMutation(
                                optimistic = { cur ->
                                    val nextPkgs = if (enabled) {
                                        (cur.config.packages + app.packageName).distinct().sorted()
                                    } else {
                                        cur.config.packages - app.packageName
                                    }
                                    cur.copy(config = cur.config.copy(packages = nextPkgs))
                                },
                                successMessage = msg
                            ) {
                                DarkniusToolsRepository.thermalSetPackage(app.packageName, enabled)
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
                                .padding(bottom = if (index < filteredApps.lastIndex) 2.dp else 0.dp)
                                .clip(itemShape),
                            shape = itemShape,
                            color = colorScheme.surfaceContainerLow
                        ) {
                            ExpressiveListItem(
                                onClick = { togglePackage(!isSelected) },
                                leadingContent = {
                                    PackageIconImage(
                                        packageName = app.packageName,
                                        contentDescription = app.label,
                                        size = 44.dp
                                    )
                                },
                                headlineContent = {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Text(
                                            text = app.label,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f, fill = false)
                                        )
                                        if (app.isGame) {
                                            ToolBadgePill(
                                                text = stringResource(R.string.thermal_filter_games),
                                                color = colorScheme.primary
                                            )
                                        }
                                    }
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
                                        checked = isSelected,
                                        onCheckedChange = togglePackage
                                    )
                                }
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ThermalHeroCard(
    status: ThermalStatus,
    vendorLabel: String,
    activeAppLabel: String?,
    isRestoring: Boolean,
    onRestoreClick: () -> Unit
) {
    val colorScheme = MaterialTheme.colorScheme
    val config = status.config
    val runtime = status.runtime
    val capabilities = status.capabilities

    val (badgeText, badgeColor) = when {
        runtime.safetyTripped -> stringResource(R.string.thermal_status_safety_cutoff) to colorScheme.error
        runtime.safetySensorUnavailable -> stringResource(R.string.thermal_status_sensor_blocked) to colorScheme.error
        runtime.engaged -> stringResource(R.string.thermal_status_active) to colorScheme.primary
        config.mode == "auto" || config.mode == "static" -> stringResource(R.string.thermal_status_idle) to colorScheme.tertiary
        else -> stringResource(R.string.thermal_status_off) to colorScheme.outline
    }

    val batteryValue = runtime.batteryTempC?.let {
        stringResource(R.string.thermal_telemetry_temp_c, it)
    } ?: stringResource(R.string.thermal_telemetry_na)

    val isSocSpoofed = runtime.spoofedMountCount > 0
    val socValue = when {
        isSocSpoofed -> stringResource(R.string.thermal_telemetry_spoofed, config.spoofTempC)
        runtime.socTempC != null -> stringResource(R.string.thermal_telemetry_temp_c, runtime.socTempC)
        else -> stringResource(R.string.thermal_telemetry_na)
    }

    val showRestore = runtime.engaged || runtime.safetyTripped || runtime.safetySensorUnavailable

    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = colorScheme.surfaceContainerLow
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                LeadingIcon(
                    icon = Icons.Rounded.LocalFireDepartment,
                    contentDescription = stringResource(R.string.thermal_hero_title),
                    contentColor = badgeColor,
                    containerColor = badgeColor.copy(alpha = 0.14f)
                )
                Text(
                    text = stringResource(R.string.thermal_hero_title),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                ToolBadgePill(
                    text = badgeText,
                    color = badgeColor
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                ThermalMetricBox(
                    label = stringResource(R.string.thermal_telemetry_battery),
                    value = batteryValue,
                    highlightError = runtime.safetyTripped || runtime.safetySensorUnavailable,
                    modifier = Modifier.weight(1f)
                )
                ThermalMetricBox(
                    label = stringResource(R.string.thermal_telemetry_soc),
                    value = socValue,
                    highlightError = false,
                    modifier = Modifier.weight(1f)
                )
            }

            if (activeAppLabel != null || runtime.pausedThermalcore) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (activeAppLabel != null) {
                        Text(
                            text = stringResource(R.string.thermal_active_package, activeAppLabel),
                            style = MaterialTheme.typography.bodySmall,
                            color = colorScheme.onSurface,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false)
                        )
                    }
                    if (runtime.pausedThermalcore) {
                        ToolBadgePill(
                            text = stringResource(R.string.thermal_thermalcore_paused),
                            color = colorScheme.tertiary
                        )
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (runtime.engaged || runtime.activeZoneCount > 0 || runtime.spoofedMountCount > 0 || runtime.stoppedServiceCount > 0) {
                    Text(
                        text = stringResource(
                            R.string.thermal_stats_zones_mounts_services,
                            runtime.activeZoneCount,
                            runtime.spoofedMountCount,
                            runtime.stoppedServiceCount
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = colorScheme.onSurfaceVariant
                    )
                }
                Text(
                    text = stringResource(
                        R.string.thermal_capabilities_summary,
                        vendorLabel,
                        capabilities.controllableZoneCount,
                        capabilities.protectedZoneCount
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = colorScheme.onSurfaceVariant
                )
            }

            if (runtime.safetySensorUnavailable) {
                ThermalWarningBanner(message = stringResource(R.string.thermal_sensor_unavailable_banner))
            }

            if (runtime.safetyTripped) {
                val trippedTemp = runtime.safetyTrippedTempC
                val bannerText = if (trippedTemp != null) {
                    stringResource(
                        R.string.thermal_safety_tripped_banner,
                        trippedTemp,
                        SAFETY_HYSTERESIS_C
                    )
                } else {
                    stringResource(R.string.thermal_safety_tripped_banner_no_temp)
                }
                ThermalWarningBanner(message = bannerText)
            }

            if (showRestore) {
                FilledTonalButton(
                    onClick = onRestoreClick,
                    enabled = !isRestoring,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp),
                    colors = if (runtime.safetyTripped || runtime.safetySensorUnavailable) {
                        ButtonDefaults.filledTonalButtonColors(
                            containerColor = colorScheme.errorContainer,
                            contentColor = colorScheme.onErrorContainer
                        )
                    } else {
                        ButtonDefaults.filledTonalButtonColors()
                    }
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Restore,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(stringResource(R.string.thermal_restore_now))
                }
            }
        }
    }
}

@Composable
private fun ThermalMetricBox(
    label: String,
    value: String,
    highlightError: Boolean,
    modifier: Modifier = Modifier
) {
    val colorScheme = MaterialTheme.colorScheme
    Surface(
        modifier = modifier,
        shape = azShape(16.dp),
        color = if (highlightError) colorScheme.errorContainer.copy(alpha = 0.6f)
        else colorScheme.surfaceContainerHigh
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp)
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = if (highlightError) colorScheme.onErrorContainer else colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = value,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold,
                color = if (highlightError) colorScheme.onErrorContainer else colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun ThermalWarningBanner(message: String) {
    val colorScheme = MaterialTheme.colorScheme
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = azShape(16.dp),
        color = colorScheme.errorContainer,
        contentColor = colorScheme.onErrorContainer
    ) {
        Row(
            modifier = Modifier.padding(12.dp),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Icon(
                imageVector = Icons.Rounded.WarningAmber,
                contentDescription = null,
                modifier = Modifier
                    .padding(top = 2.dp)
                    .size(18.dp)
            )
            Text(
                text = message,
                style = MaterialTheme.typography.bodySmall
            )
        }
    }
}

private fun resolveVendorLabel(context: Context, vendor: String): String {
    return when (vendor.lowercase(Locale.US)) {
        "mediatek" -> context.getString(R.string.thermal_vendor_mediatek)
        "qualcomm" -> context.getString(R.string.thermal_vendor_qualcomm)
        "xiaomi" -> context.getString(R.string.thermal_vendor_xiaomi)
        else -> context.getString(R.string.thermal_vendor_generic)
    }
}
