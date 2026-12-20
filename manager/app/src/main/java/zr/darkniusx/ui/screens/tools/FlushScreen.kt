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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.FlushStatus
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.ui.component.ConfirmDialogHost
import zr.darkniusx.ui.component.ExpressiveInfoCard
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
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

private enum class FlushWhitelistFilter {
    ALL,
    USER_APPS,
    PROTECTED
}

@Composable
fun FlushScreen(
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

    var status by remember { mutableStateOf(toolsViewModel.flushStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }
    val hasCached = remember { status != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var runningMode by remember { mutableStateOf<String?>(null) }
    val whitelistMutex = remember { Mutex() }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(FlushWhitelistFilter.ALL) }

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        coroutineScope {
            val statusDef = async(Dispatchers.IO) { DarkniusToolsRepository.flushStatus() }
            val appsDef = async(Dispatchers.IO) {
                toolsViewModel.ensureInstalledApps(context)
            }
            val statusRes = statusDef.await()
            val apps = appsDef.await()
            installedApps = apps
            statusRes.fold(
                onSuccess = {
                    status = it
                    toolsViewModel.updateFlush(it)
                },
                onFailure = { errorMsg = it.message ?: context.getString(R.string.tools_status_unknown) }
            )
        }
        isLoading = false
    }

    fun executeFlush(mode: String) {
        if (runningMode != null) return
        scope.launch {
            runningMode = mode
            val res = DarkniusToolsRepository.flushRun(mode)
            res.fold(
                onSuccess = { result ->
                    loadData(initial = false)
                    snackbarHostState.showSnackbar(
                        context.getString(
                            R.string.flush_done_snackbar,
                            result.reclaimedMb,
                            result.killedProcesses,
                            result.forceStoppedPackages.size
                        )
                    )
                },
                onFailure = { err ->
                    snackbarHostState.showSnackbar(
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    )
                }
            )
            runningMode = null
        }
    }

    val extremeConfirmDialog = rememberConfirmDialog(
        onConfirm = { executeFlush("extreme") }
    )
    ConfirmDialogHost(handle = extremeConfirmDialog)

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

    val whitelistSet by remember(status) {
        derivedStateOf { status?.whitelist?.toSet() ?: emptySet() }
    }

    val filteredApps by remember(installedApps, searchQuery, activeFilter, whitelistSet) {
        derivedStateOf {
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            installedApps.filter { app ->
                val matchesQuery = q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
                val isProtected = DarkniusToolsRepository.isBuiltInFlushProtected(app)
                val isWhitelisted = whitelistSet.contains(app.packageName)
                val matchesFilter = when (activeFilter) {
                    FlushWhitelistFilter.ALL -> true
                    FlushWhitelistFilter.USER_APPS -> !app.isSystem
                    FlushWhitelistFilter.PROTECTED -> isWhitelisted || isProtected
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { whitelistSet.contains(it.packageName) }
                    .thenByDescending { DarkniusToolsRepository.isBuiltInFlushProtected(it) }
                    .thenBy { it.isSystem }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun toggleWhitelist(pkg: String) {
        val prev = status
        if (prev != null) {
            val nextList = if (prev.whitelist.contains(pkg)) {
                prev.whitelist - pkg
            } else {
                prev.whitelist + pkg
            }
            status = prev.copy(
                whitelist = nextList,
                whitelistCount = nextList.size
            ).also { toolsViewModel.updateFlush(it) }
        }
        scope.launch {
            whitelistMutex.withLock {
                val res = DarkniusToolsRepository.flushWhitelistToggle(pkg)
                res.fold(
                    onSuccess = { toggleRes ->
                        status = status?.copy(
                            whitelist = toggleRes.packages,
                            whitelistCount = toggleRes.count
                        )?.also { toolsViewModel.updateFlush(it) }
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateFlush(prev)
                        }
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.tools_status_unknown)
                        )
                    }
                )
            }
        }
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.flush_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        onClick = { scope.launch { loadData(initial = false) } },
                        enabled = runningMode == null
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_flush"),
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
                        text = stringResource(R.string.flush_loading),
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
                item {
                    ToolSectionTitle(stringResource(R.string.flush_ram_section))
                    val usedFraction = if (current.memTotalKb > 0L) {
                        (current.memUsedKb.toFloat() / current.memTotalKb.toFloat()).coerceIn(0f, 1f)
                    } else {
                        0f
                    }
                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                LeadingIcon(
                                    icon = Icons.Rounded.Memory,
                                    contentDescription = stringResource(R.string.flush_ram_section)
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = stringResource(
                                            R.string.tools_status_ram_short,
                                            current.memAvailableMb,
                                            current.memTotalMb
                                        ),
                                        style = MaterialTheme.typography.titleMedium,
                                        fontWeight = FontWeight.Bold
                                    )
                                    Text(
                                        text = stringResource(
                                            R.string.flush_ram_values,
                                            current.memAvailableMb,
                                            current.memTotalMb,
                                            current.memUsedMb
                                        ),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                            LinearProgressIndicator(
                                progress = { usedFraction },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(8.dp)
                                    .clip(CircleShape),
                                color = if (usedFraction > 0.85f) colorScheme.error else colorScheme.primary,
                                trackColor = colorScheme.surfaceContainerHighest,
                                drawStopIndicator = {}
                            )
                        }
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.flush_modes_section))
                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            if (runningMode != null) {
                                Text(
                                    text = stringResource(R.string.flush_running, runningMode ?: ""),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colorScheme.primary,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }

                            FlushModeRow(
                                title = stringResource(R.string.flush_mode_safe),
                                description = stringResource(R.string.flush_mode_safe_desc),
                                actionLabel = stringResource(R.string.flush_mode_safe),
                                enabled = runningMode == null,
                                onClick = { executeFlush("safe") }
                            )

                            FlushModeRow(
                                title = stringResource(R.string.flush_mode_aggressive),
                                description = stringResource(R.string.flush_mode_aggressive_desc),
                                actionLabel = stringResource(R.string.flush_mode_aggressive),
                                enabled = runningMode == null,
                                isTonal = true,
                                onClick = { executeFlush("aggressive") }
                            )

                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Text(
                                    text = stringResource(R.string.flush_mode_extreme),
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold
                                )
                                Text(
                                    text = stringResource(R.string.flush_mode_extreme_desc),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colorScheme.onSurfaceVariant
                                )
                                Button(
                                    onClick = {
                                        extremeConfirmDialog.showConfirm(
                                            title = context.getString(R.string.flush_extreme_confirm_title),
                                            content = context.getString(R.string.flush_extreme_confirm_body),
                                            confirm = context.getString(R.string.flush_extreme_confirm_action),
                                            dismiss = context.getString(android.R.string.cancel)
                                        )
                                    },
                                    enabled = runningMode == null,
                                    colors = ButtonDefaults.buttonColors(
                                        containerColor = colorScheme.error,
                                        contentColor = colorScheme.onError
                                    ),
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 48.dp)
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Warning,
                                        contentDescription = null,
                                        modifier = Modifier.size(18.dp)
                                    )
                                    Spacer(modifier = Modifier.width(8.dp))
                                    Text(stringResource(R.string.flush_mode_extreme))
                                }
                            }
                        }
                    }
                }

                current.lastFlush?.let { last ->
                    item {
                        ToolSectionTitle(stringResource(R.string.flush_last_section))
                        val yes = stringResource(R.string.flush_yes)
                        val no = stringResource(R.string.flush_no)
                        ExpressiveList(
                            content = listOfNotNull(
                                {
                                    ExpressiveListItem(
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.CleaningServices,
                                                contentDescription = stringResource(R.string.flush_last_section)
                                            )
                                        },
                                        headlineContent = {
                                            Text(
                                                text = stringResource(
                                                    R.string.flush_last_summary,
                                                    last.mode.replaceFirstChar { it.uppercase() },
                                                    last.reclaimedMb,
                                                    last.beforeAvailableMb,
                                                    last.afterAvailableMb
                                                ),
                                                fontWeight = FontWeight.SemiBold
                                            )
                                        },
                                        supportingContent = {
                                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                                Text(
                                                    stringResource(
                                                        R.string.flush_last_metrics,
                                                        last.killedProcesses,
                                                        last.forceStoppedPackages.size,
                                                        last.skippedProtected
                                                    )
                                                )
                                                Text(
                                                    stringResource(
                                                        R.string.flush_last_kernel,
                                                        if (last.dropCachesOk) yes else no,
                                                        if (last.compactMemoryOk) yes else no,
                                                        last.timestamp
                                                    )
                                                )
                                                if (last.forceStoppedPackages.isNotEmpty()) {
                                                    Text(
                                                        text = stringResource(
                                                            R.string.flush_last_force_stopped_list,
                                                            last.forceStoppedPackages.joinToString(", ")
                                                        ),
                                                        maxLines = 3,
                                                        overflow = TextOverflow.Ellipsis
                                                    )
                                                }
                                            }
                                        }
                                    )
                                }
                            )
                        )
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.flush_whitelist_section, current.whitelistCount))
                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveInfoCard(
                                    containerColor = colorScheme.surfaceContainerLow,
                                    leadingContent = {
                                        LeadingIcon(
                                            icon = Icons.Rounded.Shield,
                                            contentDescription = null
                                        )
                                    },
                                    supportingContent = {
                                        Text(stringResource(R.string.flush_whitelist_note))
                                    }
                                )
                            }
                        )
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    ToolSearchField(
                        query = searchQuery,
                        onQueryChange = { searchQuery = it },
                        placeholder = stringResource(R.string.tools_search_apps_hint)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        FilterChip(
                            selected = activeFilter == FlushWhitelistFilter.ALL,
                            onClick = { activeFilter = FlushWhitelistFilter.ALL },
                            label = { Text(stringResource(R.string.tools_filter_all)) }
                        )
                        FilterChip(
                            selected = activeFilter == FlushWhitelistFilter.USER_APPS,
                            onClick = { activeFilter = FlushWhitelistFilter.USER_APPS },
                            label = { Text(stringResource(R.string.flush_filter_user_apps)) }
                        )
                        FilterChip(
                            selected = activeFilter == FlushWhitelistFilter.PROTECTED,
                            onClick = { activeFilter = FlushWhitelistFilter.PROTECTED },
                            label = { Text(stringResource(R.string.flush_filter_protected)) }
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (filteredApps.isEmpty()) {
                    item {
                        val hasFilters = searchQuery.isNotBlank() || activeFilter != FlushWhitelistFilter.ALL
                        ToolEmptyState(
                            message = stringResource(
                                if (hasFilters) R.string.flush_empty_whitelist else R.string.tools_empty_no_installed
                            ),
                            actionLabel = if (hasFilters) stringResource(R.string.tools_empty_clear_filters) else null,
                            onAction = if (hasFilters) {
                                {
                                    searchQuery = ""
                                    activeFilter = FlushWhitelistFilter.ALL
                                }
                            } else null
                        )
                    }
                } else {
                    itemsIndexed(
                        items = filteredApps,
                        key = { _, app -> app.packageName }
                    ) { index, app ->
                        val isBuiltIn = DarkniusToolsRepository.isBuiltInFlushProtected(app)
                        val isWhitelisted = whitelistSet.contains(app.packageName)
                        val shape = when {
                            filteredApps.size == 1 -> azShape(26.dp)
                            index == 0 -> topShape(cornerMul)
                            index == filteredApps.lastIndex -> bottomShape(cornerMul)
                            else -> middleShape(cornerMul)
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
                            color = colorScheme.surfaceContainerLow
                        ) {
                            ExpressiveListItem(
                                onClick = if (!isBuiltIn) {
                                    { toggleWhitelist(app.packageName) }
                                } else null,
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
                                        if (isBuiltIn) {
                                            ToolBadgePill(
                                                text = stringResource(R.string.flush_badge_builtin),
                                                color = colorScheme.secondary
                                            )
                                        } else if (isWhitelisted) {
                                            ToolBadgePill(
                                                text = stringResource(R.string.flush_badge_whitelisted),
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
                                    if (!isBuiltIn) {
                                        Switch(
                                            checked = isWhitelisted,
                                            onCheckedChange = { toggleWhitelist(app.packageName) }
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

@Composable
private fun FlushModeRow(
    title: String,
    description: String,
    actionLabel: String,
    enabled: Boolean,
    isTonal: Boolean = false,
    onClick: () -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.Bold
        )
        Text(
            text = description,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
        if (isTonal) {
            FilledTonalButton(
                onClick = onClick,
                enabled = enabled,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.DeleteSweep,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(actionLabel)
            }
        } else {
            OutlinedButton(
                onClick = onClick,
                enabled = enabled,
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
                Text(actionLabel)
            }
        }
    }
}
