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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Block
import androidx.compose.material.icons.rounded.DoNotDisturbOn
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import zr.darkniusx.data.FocusStatus
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.ui.component.ConnectedToggleRow
import zr.darkniusx.ui.component.ExpressiveInfoCard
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

private enum class FocusWhitelistFilter {
    USER_APPS,
    WHITELISTED,
    ALL
}

@Composable
fun FocusScreen(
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

    var status by remember { mutableStateOf(toolsViewModel.focusStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }
    val hasCached = remember { status != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var isApplying by remember { mutableStateOf(false) }
    val mutationMutex = remember { Mutex() }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(FocusWhitelistFilter.USER_APPS) }

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        coroutineScope {
            val statusDef = async(Dispatchers.IO) { DarkniusToolsRepository.focusStatus() }
            val appsDef = async(Dispatchers.IO) { toolsViewModel.ensureInstalledApps(context) }
            val statusRes = statusDef.await()
            val apps = appsDef.await()
            installedApps = apps
            statusRes.fold(
                onSuccess = {
                    status = it
                    toolsViewModel.updateFocus(it)
                },
                onFailure = {
                    errorMsg = it.message ?: context.getString(R.string.tools_status_unknown)
                }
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

    val whitelistSet by remember(status) {
        derivedStateOf { status?.config?.whitelist?.toSet() ?: emptySet() }
    }

    val filteredApps by remember(installedApps, searchQuery, activeFilter, whitelistSet) {
        derivedStateOf {
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            installedApps.filter { app ->
                val matchesQuery = q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
                val isBuiltIn = DarkniusToolsRepository.isBuiltInFocusProtected(app)
                val isWhitelisted = whitelistSet.contains(app.packageName)
                val matchesFilter = when (activeFilter) {
                    FocusWhitelistFilter.USER_APPS -> !app.isSystem
                    FocusWhitelistFilter.WHITELISTED -> isWhitelisted || isBuiltIn
                    FocusWhitelistFilter.ALL -> true
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { whitelistSet.contains(it.packageName) }
                    .thenBy { DarkniusToolsRepository.isBuiltInFocusProtected(it) }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun updateMode(mode: String) {
        if (isApplying || status?.config?.mode == mode) return
        val prev = status
        if (prev != null) {
            status = prev.copy(config = prev.config.copy(mode = mode))
        }
        scope.launch {
            mutationMutex.withLock {
                isApplying = true
                val res = DarkniusToolsRepository.focusSetMode(mode)
                res.fold(
                    onSuccess = { next ->
                        status = next
                        toolsViewModel.updateFocus(next)
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateFocus(prev)
                        }
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.tools_status_unknown)
                        )
                    }
                )
                isApplying = false
            }
        }
    }

    fun updateStrict(strict: Boolean) {
        val prev = status
        if (prev != null) {
            status = prev.copy(config = prev.config.copy(strict = strict))
        }
        scope.launch {
            mutationMutex.withLock {
                val res = DarkniusToolsRepository.focusSetStrict(strict)
                res.fold(
                    onSuccess = { next ->
                        status = next
                        toolsViewModel.updateFocus(next)
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateFocus(prev)
                        }
                        snackbarHostState.showSnackbar(
                            err.message ?: context.getString(R.string.tools_status_unknown)
                        )
                    }
                )
            }
        }
    }

    fun toggleWhitelist(pkg: String) {
        val prev = status
        if (prev != null) {
            val nextList = if (prev.config.whitelist.contains(pkg)) {
                prev.config.whitelist - pkg
            } else {
                prev.config.whitelist + pkg
            }
            status = prev.copy(config = prev.config.copy(whitelist = nextList))
                .also { toolsViewModel.updateFocus(it) }
        }
        scope.launch {
            mutationMutex.withLock {
                val res = DarkniusToolsRepository.focusWhitelistToggle(pkg)
                res.fold(
                    onSuccess = { toggleRes ->
                        val refreshed = DarkniusToolsRepository.focusStatus().getOrNull()
                        if (refreshed != null) {
                            status = refreshed
                            toolsViewModel.updateFocus(refreshed)
                        } else {
                            status = status?.let { cur ->
                                cur.copy(config = cur.config.copy(whitelist = toggleRes.packages))
                            }?.also { toolsViewModel.updateFocus(it) }
                        }
                    },
                    onFailure = { err ->
                        if (prev != null) {
                            status = prev
                            toolsViewModel.updateFocus(prev)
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
                title = stringResource(R.string.focus_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        onClick = { scope.launch { loadData(initial = false) } },
                        enabled = !isApplying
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_focus"),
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
                        text = stringResource(R.string.focus_loading),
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
                    ToolSectionTitle(stringResource(R.string.focus_status_section))
                    val engaged = current.runtime.engaged
                    val isAuto = current.config.mode == "auto"
                    val statusHeadline = when {
                        engaged -> stringResource(R.string.focus_status_engaged)
                        isAuto -> stringResource(R.string.focus_status_standby)
                        else -> stringResource(R.string.focus_status_off)
                    }
                    val statusBody = when {
                        engaged -> stringResource(
                            R.string.focus_status_metrics,
                            current.runtime.restrictedCount,
                            current.runtime.forceStoppedCount
                        )
                        isAuto -> stringResource(R.string.focus_status_idle_hint)
                        else -> stringResource(R.string.focus_status_off_hint)
                    }
                    val badgeColor = when {
                        engaged -> colorScheme.primary
                        isAuto -> colorScheme.tertiary
                        else -> colorScheme.onSurfaceVariant
                    }
                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                LeadingIcon(
                                    icon = Icons.Rounded.DoNotDisturbOn,
                                    containerColor = if (engaged) colorScheme.primaryContainer else colorScheme.surfaceContainerHigh,
                                    contentColor = if (engaged) colorScheme.onPrimaryContainer else colorScheme.onSurfaceVariant
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Text(
                                            text = statusHeadline,
                                            style = MaterialTheme.typography.titleMedium,
                                            fontWeight = FontWeight.Bold
                                        )
                                        ToolBadgePill(
                                            text = current.config.mode.replaceFirstChar { it.uppercase() },
                                            color = badgeColor
                                        )
                                    }
                                    Text(
                                        text = statusBody,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = colorScheme.onSurfaceVariant
                                    )
                                    current.runtime.activeGame?.takeIf { engaged && it.isNotBlank() }?.let { pkg ->
                                        val label = toolsViewModel.cachedAppLabels[pkg] ?: pkg
                                        Text(
                                            text = stringResource(R.string.focus_status_game_active, label),
                                            style = MaterialTheme.typography.labelMedium,
                                            color = colorScheme.primary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.focus_mode_section))
                    Surface(
                        shape = azShape(24.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            ConnectedToggleRow(
                                options = listOf("off", "auto", "manual"),
                                selected = current.config.mode,
                                label = { mode ->
                                    when (mode) {
                                        "auto" -> stringResource(R.string.focus_mode_auto)
                                        "manual" -> stringResource(R.string.focus_mode_manual)
                                        else -> stringResource(R.string.focus_mode_off)
                                    }
                                },
                                onSelect = { updateMode(it) },
                                enabled = !isApplying
                            )
                            Text(
                                text = when (current.config.mode) {
                                    "auto" -> stringResource(R.string.focus_mode_auto_desc)
                                    "manual" -> stringResource(R.string.focus_mode_manual_desc)
                                    else -> stringResource(R.string.focus_mode_off_desc)
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveSwitchItem(
                                    icon = Icons.Rounded.Block,
                                    title = stringResource(R.string.focus_strict_title),
                                    summary = stringResource(R.string.focus_strict_desc),
                                    checked = current.config.strict,
                                    onCheckedChange = { updateStrict(it) }
                                )
                            }
                        )
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.focus_whitelist_section, current.config.whitelist.size))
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
                                        Text(stringResource(R.string.focus_whitelist_note))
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
                            selected = activeFilter == FocusWhitelistFilter.USER_APPS,
                            onClick = { activeFilter = FocusWhitelistFilter.USER_APPS },
                            label = { Text(stringResource(R.string.flush_filter_user_apps)) }
                        )
                        FilterChip(
                            selected = activeFilter == FocusWhitelistFilter.WHITELISTED,
                            onClick = { activeFilter = FocusWhitelistFilter.WHITELISTED },
                            label = { Text(stringResource(R.string.focus_filter_whitelisted)) }
                        )
                        FilterChip(
                            selected = activeFilter == FocusWhitelistFilter.ALL,
                            onClick = { activeFilter = FocusWhitelistFilter.ALL },
                            label = { Text(stringResource(R.string.tools_filter_all)) }
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (filteredApps.isEmpty()) {
                    item {
                        val hasFilters = searchQuery.isNotBlank() || activeFilter != FocusWhitelistFilter.USER_APPS
                        ToolEmptyState(
                            message = stringResource(
                                if (hasFilters) R.string.focus_empty_whitelist else R.string.tools_empty_no_installed
                            ),
                            actionLabel = if (hasFilters) stringResource(R.string.tools_empty_clear_filters) else null,
                            onAction = if (hasFilters) {
                                {
                                    searchQuery = ""
                                    activeFilter = FocusWhitelistFilter.USER_APPS
                                }
                            } else null
                        )
                    }
                } else {
                    itemsIndexed(
                        items = filteredApps,
                        key = { _, app -> app.packageName }
                    ) { index, app ->
                        val isBuiltIn = DarkniusToolsRepository.isBuiltInFocusProtected(app)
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
