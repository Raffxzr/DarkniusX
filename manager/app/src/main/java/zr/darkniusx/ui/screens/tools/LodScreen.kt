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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Refresh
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
import zr.darkniusx.data.InstalledAppMeta
import zr.darkniusx.data.LodStatus
import zr.darkniusx.ui.component.ExpressiveInfoCard
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.ExpressiveRadioItem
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

private enum class LodAppFilter {
    ALL,
    SELECTED,
    GAMES
}

@Composable
fun LodScreen(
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

    var status by remember { mutableStateOf(toolsViewModel.lodStatus) }
    var installedApps by remember { mutableStateOf(toolsViewModel.installedApps) }
    val hasCached = remember { status != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var isReapplying by remember { mutableStateOf(false) }
    val lodMutex = remember { Mutex() }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(LodAppFilter.ALL) }

    suspend fun loadData(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        coroutineScope {
            val statusDef = async(Dispatchers.IO) { DarkniusToolsRepository.lodStatus() }
            val appsDef = async(Dispatchers.IO) {
                toolsViewModel.ensureInstalledApps(context)
            }
            val statusRes = statusDef.await()
            val apps = appsDef.await()
            installedApps = apps
            statusRes.fold(
                onSuccess = {
                    status = it
                    toolsViewModel.updateLod(it)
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

    val selectedPackages by remember(status) {
        derivedStateOf { status?.packages?.toSet() ?: emptySet() }
    }

    val filteredApps by remember(installedApps, searchQuery, activeFilter, selectedPackages) {
        derivedStateOf {
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            installedApps.filter { app ->
                val matchesQuery = q.isEmpty() ||
                    app.label.lowercase(Locale.getDefault()).contains(q) ||
                    app.packageName.lowercase(Locale.getDefault()).contains(q)
                val matchesFilter = when (activeFilter) {
                    LodAppFilter.ALL -> true
                    LodAppFilter.SELECTED -> selectedPackages.contains(app.packageName)
                    LodAppFilter.GAMES -> app.isGame
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<InstalledAppMeta> { selectedPackages.contains(it.packageName) }
                    .thenByDescending { it.isGame }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun runLodMutation(
        optimistic: ((LodStatus) -> LodStatus)? = null,
        successMessage: String? = null,
        block: suspend () -> Result<LodStatus>
    ) {
        val prev = status
        if (optimistic != null && prev != null) {
            val next = optimistic(prev)
            status = next
            toolsViewModel.updateLod(next)
        }
        scope.launch {
            lodMutex.withLock {
                val res = block()
                res.fold(
                    onSuccess = { updated ->
                        status = updated
                        toolsViewModel.updateLod(updated)
                        errorMsg = null
                        if (successMessage != null) {
                            snackbarHostState.showSnackbar(successMessage)
                        }
                    },
                    onFailure = { err ->
                        if (optimistic != null && prev != null) {
                            status = prev
                            toolsViewModel.updateLod(prev)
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
                title = stringResource(R.string.lod_title),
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_lod"),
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
                        text = stringResource(R.string.lod_loading),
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
                    val activeFlag = current.activeFlag
                    val headline = when {
                        current.level == 0 -> stringResource(R.string.lod_status_inactive)
                        current.effectiveActive && activeFlag != null ->
                            stringResource(R.string.lod_status_active, activeFlag)
                        else -> stringResource(R.string.lod_status_waiting_selection, current.level)
                    }
                    val detail = when {
                        current.level == 0 -> stringResource(R.string.tools_tile_lod_desc)
                        current.scope == "global" -> stringResource(R.string.lod_status_global_detail)
                        else -> stringResource(R.string.lod_status_selected_detail, current.packages.size)
                    }

                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveListItem(
                                    headlineContent = {
                                        Text(
                                            text = headline,
                                            fontWeight = FontWeight.SemiBold
                                        )
                                    },
                                    supportingContent = { Text(detail) },
                                    leadingContent = {
                                        LeadingIcon(
                                            icon = Icons.Rounded.Layers,
                                            contentDescription = stringResource(R.string.lod_title)
                                        )
                                    }
                                )
                            }
                        )
                    )
                }

                item {
                    ToolSectionTitle(stringResource(R.string.lod_section_level))
                    val levelOptions = listOf(
                        0 to stringResource(R.string.lod_level_off),
                        1 to "+1",
                        2 to "+2",
                        3 to "+3",
                        4 to "+4"
                    )
                    Surface(
                        shape = azShape(22.dp),
                        color = colorScheme.surfaceContainerLow,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                                levelOptions.forEachIndexed { index, (lvl, label) ->
                                    SegmentedButton(
                                        selected = current.level == lvl,
                                        onClick = {
                                            if (current.level != lvl) {
                                                runLodMutation(
                                                    optimistic = { cur ->
                                                        val flag = if (lvl in 1..4) "ForceTextureLodOffset$lvl" else null
                                                        val eff = flag != null && (cur.scope == "global" || cur.packages.isNotEmpty())
                                                        cur.copy(level = lvl, activeFlag = flag, effectiveActive = eff)
                                                    }
                                                ) { DarkniusToolsRepository.lodSetLevel(lvl) }
                                            }
                                        },
                                        shape = SegmentedButtonDefaults.itemShape(
                                            index = index,
                                            count = levelOptions.size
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

                            val hintRes = when (current.level) {
                                1 -> R.string.lod_level_hint_1
                                2 -> R.string.lod_level_hint_2
                                3 -> R.string.lod_level_hint_3
                                4 -> R.string.lod_level_hint_4
                                else -> R.string.lod_level_hint_0
                            }
                            Text(
                                text = stringResource(hintRes),
                                style = MaterialTheme.typography.bodySmall,
                                color = colorScheme.onSurfaceVariant
                            )

                            val reappliedMsg = stringResource(R.string.lod_reapplied)
                            FilledTonalButton(
                                onClick = {
                                    if (isReapplying) return@FilledTonalButton
                                    scope.launch {
                                        isReapplying = true
                                        lodMutex.withLock {
                                            DarkniusToolsRepository.lodApply().fold(
                                                onSuccess = { updated ->
                                                    status = updated
                                                    toolsViewModel.updateLod(updated)
                                                    errorMsg = null
                                                    snackbarHostState.showSnackbar(reappliedMsg)
                                                },
                                                onFailure = { err ->
                                                    snackbarHostState.showSnackbar(
                                                        err.message ?: context.getString(R.string.tools_status_unknown)
                                                    )
                                                }
                                            )
                                        }
                                        isReapplying = false
                                    }
                                },
                                enabled = !isReapplying,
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
                                Text(stringResource(R.string.lod_reapply))
                            }
                        }
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.lod_section_scope))
                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveRadioItem(
                                    title = stringResource(R.string.lod_scope_selected),
                                    summary = stringResource(R.string.lod_scope_selected_desc),
                                    selected = current.scope == "selected",
                                    onClick = {
                                        if (current.scope != "selected") {
                                            runLodMutation(
                                                optimistic = { cur ->
                                                    cur.copy(
                                                        scope = "selected",
                                                        effectiveActive = cur.level in 1..4 && cur.packages.isNotEmpty()
                                                    )
                                                }
                                            ) { DarkniusToolsRepository.lodSetScope("selected") }
                                        }
                                    }
                                )
                            },
                            {
                                ExpressiveRadioItem(
                                    title = stringResource(R.string.lod_scope_global),
                                    summary = stringResource(R.string.lod_scope_global_desc),
                                    selected = current.scope == "global",
                                    onClick = {
                                        if (current.scope != "global") {
                                            runLodMutation(
                                                optimistic = { cur ->
                                                    cur.copy(
                                                        scope = "global",
                                                        effectiveActive = cur.level in 1..4
                                                    )
                                                }
                                            ) { DarkniusToolsRepository.lodSetScope("global") }
                                        }
                                    }
                                )
                            }
                        )
                    )
                }

                if (current.scope == "global") {
                    item {
                        Spacer(modifier = Modifier.height(10.dp))
                        ExpressiveList(
                            content = listOf(
                                {
                                    ExpressiveInfoCard(
                                        containerColor = colorScheme.surfaceContainerLow,
                                        supportingContent = {
                                            Text(stringResource(R.string.lod_global_note))
                                        }
                                    )
                                }
                            )
                        )
                    }
                }

                item {
                    ToolSectionTitle(stringResource(R.string.lod_section_apps, current.packages.size))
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
                            selected = activeFilter == LodAppFilter.ALL,
                            onClick = { activeFilter = LodAppFilter.ALL },
                            label = { Text(stringResource(R.string.tools_filter_all)) }
                        )
                        FilterChip(
                            selected = activeFilter == LodAppFilter.SELECTED,
                            onClick = { activeFilter = LodAppFilter.SELECTED },
                            label = { Text(stringResource(R.string.tools_filter_selected)) }
                        )
                        FilterChip(
                            selected = activeFilter == LodAppFilter.GAMES,
                            onClick = { activeFilter = LodAppFilter.GAMES },
                            label = { Text(stringResource(R.string.tools_filter_games)) }
                        )
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (filteredApps.isEmpty()) {
                    item {
                        val hasFilters = searchQuery.isNotBlank() || activeFilter != LodAppFilter.ALL
                        ToolEmptyState(
                            message = stringResource(
                                if (hasFilters) R.string.lod_empty_apps else R.string.tools_empty_no_installed
                            ),
                            actionLabel = if (hasFilters) stringResource(R.string.tools_empty_clear_filters) else null,
                            onAction = if (hasFilters) {
                                {
                                    searchQuery = ""
                                    activeFilter = LodAppFilter.ALL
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
                        val shape = when {
                            filteredApps.size == 1 -> azShape(26.dp)
                            index == 0 -> topShape(cornerMul)
                            index == filteredApps.lastIndex -> bottomShape(cornerMul)
                            else -> middleShape(cornerMul)
                        }

                        val toggleLodPkg = {
                            runLodMutation(
                                optimistic = { cur ->
                                    val nextPkgs = if (cur.packages.contains(app.packageName)) {
                                        cur.packages - app.packageName
                                    } else {
                                        cur.packages + app.packageName
                                    }
                                    cur.copy(
                                        packages = nextPkgs,
                                        effectiveActive = cur.level in 1..4 && (cur.scope == "global" || nextPkgs.isNotEmpty())
                                    )
                                }
                            ) {
                                DarkniusToolsRepository.lodTogglePackage(app.packageName)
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
                            color = colorScheme.surfaceContainerLow
                        ) {
                            ExpressiveListItem(
                                onClick = toggleLodPkg,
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
                                                text = stringResource(R.string.tools_filter_games),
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
                                        onCheckedChange = { toggleLodPkg() }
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
