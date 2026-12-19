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

import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AcUnit
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.LockOpen
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Restore
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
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
import zr.darkniusx.R
import zr.darkniusx.data.AndroidUserInfo
import zr.darkniusx.data.AppPackageEntry
import zr.darkniusx.data.AppsListResponse
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.ui.component.ConfirmDialogHost
import zr.darkniusx.ui.component.ExpressiveDropdownItem
import zr.darkniusx.ui.component.ExpressiveList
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
import zr.darkniusx.ui.screens.ToolRebootBanner
import zr.darkniusx.ui.screens.ToolSearchField
import zr.darkniusx.ui.screens.ToolSubTopAppBar
import zr.darkniusx.ui.screens.formatRootManagerName
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.util.RebootManager
import zr.darkniusx.ui.viewmodel.ToolsViewModel
import java.util.Locale

private enum class AppManagerFilter {
    ALL,
    USER,
    SYSTEM,
    FROZEN,
    DEBLOATED
}

private data class ManagedAppRow(
    val entry: AppPackageEntry,
    val label: String,
    val isCritical: Boolean
)

@Composable
fun AppManagerScreen(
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

    var users by remember { mutableStateOf(toolsViewModel.appsUsers) }
    var selectedUserId by rememberSaveable { mutableIntStateOf(toolsViewModel.selectedUserId) }
    var appsResponse by remember { mutableStateOf(toolsViewModel.appsResponse) }
    val cachedLabels = toolsViewModel.cachedAppLabels

    val hasCached = remember { users.isNotEmpty() && appsResponse != null }
    var isLoading by remember { mutableStateOf(!hasCached) }
    var activePkgMutation by remember { mutableStateOf<String?>(null) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    val pendingReboot by RebootManager.pendingReboot.collectAsState()

    var searchQuery by rememberSaveable { mutableStateOf("") }
    var activeFilter by rememberSaveable { mutableStateOf(AppManagerFilter.ALL) }
    var pendingDebloatPkg by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingDebloatLabel by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingDebloatUserId by rememberSaveable { mutableIntStateOf(0) }

    val rebootConfirmDialog = rememberConfirmDialog(
        onConfirm = { Shell.cmd("svc power reboot || reboot").submit() }
    )
    ConfirmDialogHost(handle = rebootConfirmDialog)

    suspend fun loadAppsForUser(uid: Int, refreshLabels: Boolean) {
        errorMsg = null
        coroutineScope {
            val listDef = async(Dispatchers.IO) { DarkniusToolsRepository.appsList(uid) }
            val labelsDef = async(Dispatchers.IO) {
                toolsViewModel.ensureInstalledApps(context, force = refreshLabels)
            }

            val listRes = listDef.await()
            val pmApps = labelsDef.await()
            if (pmApps.isNotEmpty()) {
                pmApps.forEach { cachedLabels[it.packageName] = it.label }
            }

            listRes.fold(
                onSuccess = { response ->
                    val archiveLabels = DarkniusToolsRepository.resolveArchiveLabels(
                        context = context,
                        entries = response.packages,
                        knownLabels = cachedLabels
                    )
                    if (archiveLabels.isNotEmpty()) {
                        toolsViewModel.putAppLabels(archiveLabels)
                    }
                    appsResponse = response
                    selectedUserId = response.userId
                    toolsViewModel.updateAppsResponse(response)
                },
                onFailure = { err ->
                    errorMsg = err.message ?: context.getString(R.string.tools_status_unknown)
                }
            )
        }
    }

    suspend fun loadInitial(initial: Boolean) {
        if (initial) isLoading = true
        errorMsg = null
        val usersRes = DarkniusToolsRepository.appsUsers()
        usersRes.fold(
            onSuccess = { usersList ->
                val list = usersList.users.ifEmpty {
                    listOf(AndroidUserInfo(id = 0, name = "Owner", running = true))
                }
                users = list
                toolsViewModel.updateAppsUsers(list)
                val targetUid = if (selectedUserId >= 0 && list.any { it.id == selectedUserId }) {
                    selectedUserId
                } else {
                    list.firstOrNull { it.running }?.id ?: list.first().id
                }
                loadAppsForUser(targetUid, refreshLabels = initial)
            },
            onFailure = { err ->
                errorMsg = err.message ?: context.getString(R.string.tools_status_unknown)
            }
        )
        isLoading = false
    }

    fun executeDebloat(userId: Int, pkg: String, label: String) {
        if (activePkgMutation != null) return
        scope.launch {
            activePkgMutation = pkg
            DarkniusToolsRepository.appsDebloat(userId, pkg).fold(
                onSuccess = { res ->
                    if (res.rebootRequired) {
                        RebootManager.markRebootRequired("tools_apps_mask")
                    }
                    loadAppsForUser(userId, refreshLabels = false)
                    snackbarHostState.showSnackbar(
                        context.getString(R.string.apps_debloated_snackbar, label)
                    )
                },
                onFailure = { err ->
                    snackbarHostState.showSnackbar(
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    )
                }
            )
            activePkgMutation = null
        }
    }

    val debloatConfirmDialog = rememberConfirmDialog(
        onConfirm = {
            val targetPkg = pendingDebloatPkg
            val targetLabel = pendingDebloatLabel ?: targetPkg
            val targetUid = pendingDebloatUserId
            pendingDebloatPkg = null
            pendingDebloatLabel = null
            if (targetPkg != null && targetLabel != null) {
                executeDebloat(targetUid, targetPkg, targetLabel)
            }
        },
        onDismiss = {
            pendingDebloatPkg = null
            pendingDebloatLabel = null
        }
    )
    ConfirmDialogHost(handle = debloatConfirmDialog)

    LaunchedEffect(Unit) {
        RebootManager.refreshModuleFlag()
        loadInitial(initial = !hasCached)
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState
    )

    val rootManagerLabel = remember(appsResponse) {
        formatRootManagerName(appsResponse?.rootManager ?: "kernelsu")
    }

    val visibleApps by remember(appsResponse, searchQuery, activeFilter) {
        derivedStateOf {
            val entries = appsResponse?.packages.orEmpty()
            val q = searchQuery.trim().lowercase(Locale.getDefault())
            entries.map { entry ->
                val label = cachedLabels[entry.packageName] ?: entry.packageName
                ManagedAppRow(
                    entry = entry,
                    label = label,
                    isCritical = DarkniusToolsRepository.CRITICAL_SYSTEM_PACKAGES.contains(entry.packageName)
                )
            }.filter { row ->
                val matchesQuery = q.isEmpty() ||
                    row.label.lowercase(Locale.getDefault()).contains(q) ||
                    row.entry.packageName.lowercase(Locale.getDefault()).contains(q)
                val matchesFilter = when (activeFilter) {
                    AppManagerFilter.ALL -> true
                    AppManagerFilter.USER -> !row.entry.isSystem
                    AppManagerFilter.SYSTEM -> row.entry.isSystem
                    AppManagerFilter.FROZEN -> row.entry.frozen
                    AppManagerFilter.DEBLOATED -> row.entry.debloated
                }
                matchesQuery && matchesFilter
            }.sortedWith(
                compareByDescending<ManagedAppRow> { it.entry.debloated }
                    .thenByDescending { it.entry.frozen }
                    .thenBy { it.label.lowercase(Locale.getDefault()) }
            )
        }
    }

    fun toggleFreeze(row: ManagedAppRow) {
        if (activePkgMutation != null) return
        val pkg = row.entry.packageName
        val willFreeze = !row.entry.frozen
        scope.launch {
            activePkgMutation = pkg
            val res = if (willFreeze) {
                DarkniusToolsRepository.appsFreeze(selectedUserId, pkg)
            } else {
                DarkniusToolsRepository.appsUnfreeze(selectedUserId, pkg)
            }
            res.fold(
                onSuccess = { freezeRes ->
                    appsResponse = appsResponse?.let { current ->
                        current.copy(
                            packages = current.packages.map {
                                if (it.packageName == pkg) it.copy(frozen = freezeRes.frozen) else it
                            }
                        )
                    }?.also { toolsViewModel.updateAppsResponse(it) }
                    val msgRes = if (freezeRes.frozen) {
                        R.string.apps_frozen_snackbar
                    } else {
                        R.string.apps_unfrozen_snackbar
                    }
                    snackbarHostState.showSnackbar(context.getString(msgRes, row.label))
                },
                onFailure = { err ->
                    snackbarHostState.showSnackbar(
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    )
                }
            )
            activePkgMutation = null
        }
    }

    fun restorePackage(row: ManagedAppRow) {
        if (activePkgMutation != null) return
        val pkg = row.entry.packageName
        scope.launch {
            activePkgMutation = pkg
            DarkniusToolsRepository.appsRestore(selectedUserId, pkg).fold(
                onSuccess = { res ->
                    if (res.rebootRequired) {
                        RebootManager.markRebootRequired("tools_apps_mask")
                    }
                    loadAppsForUser(selectedUserId, refreshLabels = false)
                    val message = if (!res.restored && res.removedOrphanEntry) {
                        context.getString(R.string.apps_orphan_removed_snackbar)
                    } else {
                        context.getString(R.string.apps_restored_snackbar, row.label)
                    }
                    snackbarHostState.showSnackbar(message)
                },
                onFailure = { err ->
                    snackbarHostState.showSnackbar(
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    )
                }
            )
            activePkgMutation = null
        }
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            ToolSubTopAppBar(
                title = stringResource(R.string.apps_title),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior,
                actions = {
                    IconButton(
                        onClick = {
                            scope.launch {
                                isLoading = true
                                loadAppsForUser(selectedUserId, refreshLabels = true)
                                isLoading = false
                            }
                        },
                        enabled = activePkgMutation == null && !isLoading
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
                .gamepadScreenEntry(scopeKey = "subscreen:tools_apps"),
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
                        text = stringResource(R.string.apps_loading),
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
                        message = err,
                        onRetry = { scope.launch { loadInitial(initial = true) } }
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

            if (users.isNotEmpty() && appsResponse != null) {
                item {
                    val userLabels = users.map { u ->
                        val base = stringResource(R.string.apps_user_label, u.id, u.name)
                        if (u.running) "$base (${stringResource(R.string.apps_user_running)})" else base
                    }
                    val selectedUserIdx = users.indexOfFirst { it.id == selectedUserId }.coerceAtLeast(0)

                    ExpressiveList(
                        content = listOf(
                            {
                                ExpressiveDropdownItem(
                                    icon = Icons.Rounded.Person,
                                    title = stringResource(R.string.apps_user_selector),
                                    summary = stringResource(R.string.apps_root_manager, rootManagerLabel),
                                    items = userLabels,
                                    enabled = activePkgMutation == null,
                                    selectedIndex = selectedUserIdx,
                                    onItemSelected = { idx ->
                                        val picked = users.getOrNull(idx) ?: return@ExpressiveDropdownItem
                                        if (picked.id != selectedUserId) {
                                            scope.launch {
                                                isLoading = true
                                                loadAppsForUser(picked.id, refreshLabels = false)
                                                isLoading = false
                                            }
                                        }
                                    }
                                )
                            }
                        )
                    )
                    Spacer(modifier = Modifier.height(12.dp))
                }

                item {
                    ToolSearchField(
                        query = searchQuery,
                        onQueryChange = { searchQuery = it },
                        placeholder = stringResource(R.string.tools_search_apps_hint)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        val filters = listOf(
                            AppManagerFilter.ALL to R.string.tools_filter_all,
                            AppManagerFilter.USER to R.string.tools_filter_user,
                            AppManagerFilter.SYSTEM to R.string.tools_filter_system,
                            AppManagerFilter.FROZEN to R.string.apps_filter_frozen,
                            AppManagerFilter.DEBLOATED to R.string.apps_filter_debloated
                        )
                        filters.forEach { (filter, labelRes) ->
                            FilterChip(
                                selected = activeFilter == filter,
                                onClick = { activeFilter = filter },
                                label = { Text(stringResource(labelRes)) }
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                if (visibleApps.isEmpty()) {
                    item {
                        val hasFilters = searchQuery.isNotBlank() || activeFilter != AppManagerFilter.ALL
                        ToolEmptyState(
                            message = stringResource(R.string.apps_empty_list),
                            actionLabel = if (hasFilters) stringResource(R.string.tools_empty_clear_filters) else null,
                            onAction = if (hasFilters) {
                                {
                                    searchQuery = ""
                                    activeFilter = AppManagerFilter.ALL
                                }
                            } else null
                        )
                    }
                } else {
                    itemsIndexed(
                        items = visibleApps,
                        key = { _, row -> "${selectedUserId}_${row.entry.packageName}" }
                    ) { index, row ->
                        val shape = when {
                            visibleApps.size == 1 -> azShape(26.dp)
                            index == 0 -> topShape(cornerMul)
                            index == visibleApps.lastIndex -> bottomShape(cornerMul)
                            else -> middleShape(cornerMul)
                        }
                        val rowBusy = activePkgMutation == row.entry.packageName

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
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                                ) {
                                    PackageIconImage(
                                        packageName = row.entry.packageName,
                                        contentDescription = row.label,
                                        size = 44.dp,
                                        apkPath = row.entry.apkPath
                                    )
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = row.label,
                                            style = MaterialTheme.typography.titleMedium,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        if (row.label != row.entry.packageName) {
                                            Text(
                                                text = row.entry.packageName,
                                                style = MaterialTheme.typography.bodySmall,
                                                color = colorScheme.outline,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                        Row(
                                            modifier = Modifier.padding(top = 6.dp),
                                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                                        ) {
                                            ToolBadgePill(
                                                text = stringResource(
                                                    if (row.entry.isSystem) R.string.tools_filter_system
                                                    else R.string.tools_filter_user
                                                ),
                                                color = if (row.entry.isSystem) colorScheme.secondary else colorScheme.primary
                                            )
                                            if (row.entry.frozen) {
                                                ToolBadgePill(
                                                    text = stringResource(R.string.apps_badge_frozen),
                                                    color = colorScheme.tertiary
                                                )
                                            }
                                            if (row.entry.debloated) {
                                                ToolBadgePill(
                                                    text = stringResource(R.string.apps_badge_debloated),
                                                    color = colorScheme.error
                                                )
                                            }
                                            if (row.isCritical) {
                                                ToolBadgePill(
                                                    text = stringResource(R.string.apps_badge_protected),
                                                    color = colorScheme.outline
                                                )
                                            }
                                        }
                                    }
                                }

                                if (row.isCritical) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Lock,
                                            contentDescription = null,
                                            tint = colorScheme.onSurfaceVariant,
                                            modifier = Modifier.size(16.dp)
                                        )
                                        Text(
                                            text = stringResource(R.string.apps_protected_hint),
                                            style = MaterialTheme.typography.bodySmall,
                                            color = colorScheme.onSurfaceVariant
                                        )
                                    }
                                    if (row.entry.frozen) {
                                        OutlinedButton(
                                            onClick = { toggleFreeze(row) },
                                            enabled = activePkgMutation == null,
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .heightIn(min = 48.dp)
                                        ) {
                                            Icon(
                                                imageVector = Icons.Rounded.LockOpen,
                                                contentDescription = null,
                                                modifier = Modifier.size(18.dp)
                                            )
                                            Spacer(modifier = Modifier.width(6.dp))
                                            Text(stringResource(R.string.apps_action_unfreeze))
                                        }
                                    }
                                } else {
                                    if (row.entry.debloated) {
                                        Text(
                                            text = if (row.entry.masked) {
                                                stringResource(R.string.apps_debloated_hint, rootManagerLabel)
                                            } else {
                                                stringResource(R.string.apps_uninstalled_hint)
                                            },
                                            style = MaterialTheme.typography.bodySmall,
                                            color = colorScheme.onSurfaceVariant
                                        )
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        if (!row.entry.debloated) {
                                            FilledTonalButton(
                                                onClick = { toggleFreeze(row) },
                                                enabled = activePkgMutation == null,
                                                modifier = Modifier
                                                    .weight(1f)
                                                    .heightIn(min = 48.dp)
                                            ) {
                                                Icon(
                                                    imageVector = if (row.entry.frozen) {
                                                        Icons.Rounded.LockOpen
                                                    } else {
                                                        Icons.Rounded.AcUnit
                                                    },
                                                    contentDescription = null,
                                                    modifier = Modifier.size(18.dp)
                                                )
                                                Spacer(modifier = Modifier.width(6.dp))
                                                Text(
                                                    text = stringResource(
                                                        if (row.entry.frozen) R.string.apps_action_unfreeze
                                                        else R.string.apps_action_freeze
                                                    ),
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                            OutlinedButton(
                                                onClick = {
                                                    pendingDebloatPkg = row.entry.packageName
                                                    pendingDebloatLabel = row.label
                                                    pendingDebloatUserId = selectedUserId
                                                    val body = if (row.entry.isSystem) {
                                                        context.getString(
                                                            R.string.apps_debloat_confirm_body_system,
                                                            row.entry.packageName,
                                                            selectedUserId,
                                                            rootManagerLabel
                                                        )
                                                    } else {
                                                        context.getString(
                                                            R.string.apps_debloat_confirm_body_user,
                                                            row.entry.packageName,
                                                            selectedUserId
                                                        )
                                                    }
                                                    debloatConfirmDialog.showConfirm(
                                                        title = context.getString(R.string.apps_debloat_confirm_title, row.label),
                                                        content = body,
                                                        confirm = context.getString(R.string.apps_debloat_confirm_btn),
                                                        dismiss = context.getString(android.R.string.cancel)
                                                    )
                                                },
                                                enabled = activePkgMutation == null,
                                                colors = ButtonDefaults.outlinedButtonColors(
                                                    contentColor = colorScheme.error
                                                ),
                                                modifier = Modifier
                                                    .weight(1f)
                                                    .heightIn(min = 48.dp)
                                            ) {
                                                Icon(
                                                    imageVector = Icons.Rounded.DeleteSweep,
                                                    contentDescription = null,
                                                    modifier = Modifier.size(18.dp)
                                                )
                                                Spacer(modifier = Modifier.width(6.dp))
                                                Text(
                                                    text = stringResource(R.string.apps_action_debloat),
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                        } else {
                                            FilledTonalButton(
                                                onClick = { restorePackage(row) },
                                                enabled = activePkgMutation == null,
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .heightIn(min = 48.dp)
                                            ) {
                                                Icon(
                                                    imageVector = Icons.Rounded.Restore,
                                                    contentDescription = null,
                                                    modifier = Modifier.size(18.dp)
                                                )
                                                Spacer(modifier = Modifier.width(8.dp))
                                                Text(
                                                    text = if (rowBusy) {
                                                        "${stringResource(R.string.apps_action_restore)}…"
                                                    } else {
                                                        stringResource(R.string.apps_action_restore)
                                                    }
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
