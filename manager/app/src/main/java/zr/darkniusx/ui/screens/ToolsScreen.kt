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

package zr.darkniusx.ui.screens

import android.content.Context
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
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
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.BatterySaver
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.NavController
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import zr.darkniusx.R
import zr.darkniusx.data.AppsListResponse
import zr.darkniusx.data.CleanerStatus
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DozeStatus
import zr.darkniusx.data.FlushStatus
import zr.darkniusx.data.FstrimStatus
import zr.darkniusx.data.LodStatus
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.GamepadActionBadge
import zr.darkniusx.ui.component.HorizontalNav
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.LocalIsCurrentPagerPage
import zr.darkniusx.ui.component.LocalMainPagerActive
import zr.darkniusx.ui.component.LocalPagerPageIndex
import zr.darkniusx.ui.component.NavDockAction
import zr.darkniusx.ui.component.PublishNavDockActions
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.SkeletonSettingsList
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.appBarFade
import zr.darkniusx.ui.component.gamepadNotFocusable
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.component.isLandscapeNav
import zr.darkniusx.ui.component.navBarBottomClearance
import zr.darkniusx.ui.component.navBarEndClearance
import zr.darkniusx.ui.component.safeAreaStartInset
import zr.darkniusx.ui.mainscreens.ExpressiveTile
import zr.darkniusx.ui.theme.azShape

private data class ToolsHubState(
    val lod: LodStatus? = null,
    val flush: FlushStatus? = null,
    val cleaner: CleanerStatus? = null,
    val fstrim: FstrimStatus? = null,
    val doze: DozeStatus? = null,
    val apps: AppsListResponse? = null,
    val error: String? = null,
    val isPartialError: Boolean = false
)

@Composable
fun ToolsScreen(navController: NavController) {
    val scrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState())
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    val colorScheme = MaterialTheme.colorScheme
    val scaffoldColor = ScaffoldContainerColor(colorScheme.surface)

    val isCurrentPage = LocalIsCurrentPagerPage.current
    val isPagerActive = LocalMainPagerActive.current
    val pageIndex = LocalPagerPageIndex.current

    var hubState by remember { mutableStateOf(ToolsHubState()) }
    var hasLoadedOnce by remember { mutableStateOf(false) }
    var isLoading by remember { mutableStateOf(false) }
    var isRefreshing by remember { mutableStateOf(false) }

    suspend fun refreshStatus(initial: Boolean) {
        if (isLoading || isRefreshing) return
        if (initial) isLoading = true else isRefreshing = true
        try {
            val loaded = loadAllToolSummaries()
            hubState = loaded
            hasLoadedOnce = true
        } finally {
            isLoading = false
            isRefreshing = false
        }
    }

    LaunchedEffect(isCurrentPage) {
        if (isCurrentPage) {
            refreshStatus(initial = !hasLoadedOnce)
        }
    }

    DisposableEffect(lifecycleOwner, isCurrentPage) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME && isCurrentPage && hasLoadedOnce && !isLoading && !isRefreshing) {
                scope.launch { refreshStatus(initial = false) }
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    RegisterGamepadActions(
        enabled = isCurrentPage && isPagerActive,
        hasTopAction = true,
        onTopAction = { scope.launch { refreshStatus(initial = false) } },
        scrollState = listState,
        onScrollDelta = { delta ->
            scrollBehavior.state.heightOffset =
                (scrollBehavior.state.heightOffset - delta)
                    .coerceIn(scrollBehavior.state.heightOffsetLimit, 0f)
        }
    )

    Scaffold(
        modifier = if (!isLandscapeNav()) Modifier.nestedScroll(scrollBehavior.nestedScrollConnection) else Modifier,
        topBar = {
            if (!isLandscapeNav()) {
                ToolsTopAppBar(
                    scrollBehavior = scrollBehavior,
                    isRefreshing = isRefreshing,
                    onRefreshClick = { scope.launch { refreshStatus(initial = false) } }
                )
            }
            PublishNavDockActions(
                listOf(
                    NavDockAction(
                        icon = Icons.Rounded.Refresh,
                        contentDescription = stringResource(R.string.tools_cd_refresh),
                        onClick = { scope.launch { refreshStatus(initial = false) } },
                        topActionBadge = true
                    )
                )
            )
        },
        snackbarHost = {
            ZenithSnackbarHost(
                hostState = snackbarHostState,
                portraitBottomPadding = 100.dp,
                landscapeDockClearance = true
            )
        },
        containerColor = scaffoldColor,
        contentColor = ScaffoldContentColor()
    ) { innerPadding ->
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .hazePageSource()
                .gamepadScreenEntry(page = pageIndex),
            contentPadding = PaddingValues(
                top = innerPadding.calculateTopPadding(),
                start = 16.dp + safeAreaStartInset(),
                end = 16.dp + navBarEndClearance(),
                bottom = navBarBottomClearance(
                    WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                )
            )
        ) {
            if (isLoading || !hasLoadedOnce) {
                item {
                    Spacer(modifier = Modifier.height(16.dp))
                    Text(
                        text = stringResource(R.string.tools_loading),
                        style = MaterialTheme.typography.bodyMedium,
                        color = colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp)
                    )
                    SkeletonSettingsList(rowCount = 5)
                }
                return@LazyColumn
            }

            hubState.error?.let { errMsg ->
                item {
                    Spacer(modifier = Modifier.height(12.dp))
                    ToolErrorCard(
                        title = stringResource(
                            if (hubState.isPartialError) R.string.tools_partial_error_title
                            else R.string.tools_error_title
                        ),
                        message = errMsg,
                        onRetry = { scope.launch { refreshStatus(initial = false) } }
                    )
                }
            }

            item {
                ToolSectionTitle(stringResource(R.string.tools_section_graphics_memory))
            }

            item {
                val lodValue = formatLodSummary(context, hubState.lod)
                val flushValue = formatFlushSummary(context, hubState.flush)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    ExpressiveTile(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Layers,
                        label = stringResource(R.string.tools_tile_lod),
                        value = lodValue,
                        highlight = hubState.lod?.effectiveActive == true,
                        showArrow = true,
                        isLoading = isRefreshing,
                        focusKey = "tools.lod",
                        horizontalNav = HorizontalNav.BLOCK_LEFT,
                        onClick = { navController.navigate("tools/lod") }
                    )
                    ExpressiveTile(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Memory,
                        label = stringResource(R.string.tools_tile_flush),
                        value = flushValue,
                        highlight = hubState.flush?.lastFlush != null,
                        showArrow = true,
                        isLoading = isRefreshing,
                        focusKey = "tools.flush",
                        horizontalNav = HorizontalNav.BLOCK_RIGHT,
                        onClick = { navController.navigate("tools/flush") }
                    )
                }
            }

            item {
                ToolSectionTitle(stringResource(R.string.tools_section_maintenance))
            }

            item {
                val cleanerSummary = formatCleanerSummary(context, hubState.cleaner)
                val fstrimSummary = formatFstrimSummary(context, hubState.fstrim)
                val dozeSummary = formatDozeSummary(context, hubState.doze)

                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                onClick = { navController.navigate("tools/maintenance?section=cleaner") },
                                focusKey = "tools.cleaner",
                                headlineContent = { Text(stringResource(R.string.tools_item_cleaner)) },
                                supportingContent = { Text(cleanerSummary) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.CleaningServices,
                                        contentDescription = stringResource(R.string.tools_item_cleaner)
                                    )
                                },
                                trailingContent = {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { navController.navigate("tools/maintenance?section=fstrim") },
                                focusKey = "tools.fstrim",
                                headlineContent = { Text(stringResource(R.string.tools_item_fstrim)) },
                                supportingContent = { Text(fstrimSummary) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.Storage,
                                        contentDescription = stringResource(R.string.tools_item_fstrim)
                                    )
                                },
                                trailingContent = {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { navController.navigate("tools/maintenance?section=doze") },
                                focusKey = "tools.doze",
                                headlineContent = { Text(stringResource(R.string.tools_item_doze)) },
                                supportingContent = { Text(dozeSummary) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.BatterySaver,
                                        contentDescription = stringResource(R.string.tools_item_doze)
                                    )
                                },
                                trailingContent = {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                }
                            )
                        }
                    )
                )
            }

            item {
                ToolSectionTitle(stringResource(R.string.tools_section_apps))
            }

            item {
                val appsSummary = formatAppsSummary(context, hubState.apps)
                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                onClick = { navController.navigate("tools/apps") },
                                focusKey = "tools.apps",
                                headlineContent = { Text(stringResource(R.string.tools_item_apps)) },
                                supportingContent = { Text(appsSummary) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.Apps,
                                        contentDescription = stringResource(R.string.tools_item_apps)
                                    )
                                },
                                trailingContent = {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                }
                            )
                        }
                    )
                )
            }
        }
    }
}

private suspend fun loadAllToolSummaries(): ToolsHubState = coroutineScope {
    val lodDef = async(Dispatchers.IO) { DarkniusToolsRepository.lodStatus() }
    val flushDef = async(Dispatchers.IO) { DarkniusToolsRepository.flushStatus() }
    val cleanerDef = async(Dispatchers.IO) { DarkniusToolsRepository.cleanerStatus() }
    val fstrimDef = async(Dispatchers.IO) { DarkniusToolsRepository.fstrimStatus() }
    val dozeDef = async(Dispatchers.IO) { DarkniusToolsRepository.dozeStatus() }
    val appsDef = async(Dispatchers.IO) {
        val usersRes = DarkniusToolsRepository.appsUsers()
        val uid = usersRes.getOrNull()?.users?.firstOrNull { it.running }?.id
            ?: usersRes.getOrNull()?.users?.firstOrNull()?.id
            ?: 0
        DarkniusToolsRepository.appsList(uid)
    }

    val lod = lodDef.await()
    val flush = flushDef.await()
    val cleaner = cleanerDef.await()
    val fstrim = fstrimDef.await()
    val doze = dozeDef.await()
    val apps = appsDef.await()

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

    ToolsHubState(
        lod = lod.getOrNull(),
        flush = flush.getOrNull(),
        cleaner = cleaner.getOrNull(),
        fstrim = fstrim.getOrNull(),
        doze = doze.getOrNull(),
        apps = apps.getOrNull(),
        error = errors.takeIf { it.isNotEmpty() }?.joinToString("\n"),
        isPartialError = errors.isNotEmpty() && !allFailed
    )
}

private fun formatLodSummary(context: Context, status: LodStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    if (status.level <= 0) return context.getString(R.string.tools_status_off)
    if (!status.effectiveActive && status.scope == "selected") {
        return context.getString(R.string.tools_status_lod_pending, status.level)
    }
    val scopeLabel = if (status.scope == "global") {
        context.getString(R.string.lod_scope_global)
    } else {
        "${status.packages.size}"
    }
    return context.getString(R.string.tools_status_lod_active, status.level, scopeLabel)
}

private fun formatFlushSummary(context: Context, status: FlushStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    return context.getString(R.string.tools_status_ram_short, status.memAvailableMb, status.memTotalMb)
}

internal fun cleanerIntervalLabel(context: Context, minutes: Long): String {
    return when (minutes) {
        0L -> context.getString(R.string.cleaner_schedule_off)
        60L -> context.getString(R.string.cleaner_schedule_1h)
        180L -> context.getString(R.string.cleaner_schedule_3h)
        360L -> context.getString(R.string.cleaner_schedule_6h)
        720L -> context.getString(R.string.cleaner_schedule_12h)
        1440L -> context.getString(R.string.cleaner_schedule_24h)
        else -> context.getString(R.string.cleaner_schedule_custom, minutes)
    }
}

private fun formatCleanerSummary(context: Context, status: CleanerStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val interval = cleanerIntervalLabel(context, status.intervalMinutes)
    val lastRun = status.lastRun
    return if (lastRun != null) {
        context.getString(
            R.string.tools_status_cleaner_with_run,
            interval,
            DarkniusToolsRepository.formatBytes(lastRun.bytesReclaimed)
        )
    } else {
        context.getString(R.string.tools_status_cleaner_summary, interval, status.excludedPackages.size)
    }
}

private fun formatFstrimSummary(context: Context, status: FstrimStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val mounts = status.writableMounts.size
    val lastRun = status.lastRun
    return if (lastRun != null) {
        context.getString(
            R.string.tools_status_fstrim_with_run,
            mounts,
            DarkniusToolsRepository.formatBytes(lastRun.trimmedBytes)
        )
    } else {
        context.getString(R.string.tools_status_fstrim_mounts, mounts)
    }
}

private fun formatDozeSummary(context: Context, status: DozeStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val on = context.getString(R.string.tools_status_on)
    val off = context.getString(R.string.tools_status_off)
    return context.getString(
        R.string.tools_status_doze_summary,
        if (status.gmsDozeEnabled) on else off,
        if (status.deepSleepEnabled) on else off,
        status.patchedCount
    )
}

internal fun formatRootManagerName(raw: String): String {
    return when (raw.lowercase()) {
        "kernelsu" -> "KernelSU"
        "apatch" -> "APatch"
        "magisk" -> "Magisk"
        else -> raw
    }
}

private fun formatAppsSummary(context: Context, status: AppsListResponse?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val frozenCount = status.packages.count { it.frozen }
    val debloatedCount = status.packages.count { it.debloated }
    return context.getString(
        R.string.tools_status_apps_summary,
        formatRootManagerName(status.rootManager),
        frozenCount,
        debloatedCount
    )
}

@Composable
private fun ToolsTopAppBar(
    scrollBehavior: TopAppBarScrollBehavior,
    isRefreshing: Boolean,
    onRefreshClick: () -> Unit
) {
    val colorScheme = MaterialTheme.colorScheme
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .gamepadNotFocusable()
            .appBarFade(colorScheme.surface, scrollBehavior.state.overlappedFraction)
            .statusBarsPadding()
    ) {
        LargeFlexibleTopAppBar(
            navigationIcon = {
                Box(
                    modifier = Modifier
                        .padding(start = 16.dp, end = 12.dp, top = 8.dp, bottom = 8.dp)
                        .size(38.dp)
                        .clip(CircleShape)
                        .background(colorScheme.surfaceVariant)
                ) {
                    Image(
                        painter = painterResource(R.drawable.avatar),
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize()
                    )
                }
            },
            title = {
                Text(
                    text = stringResource(R.string.nav_tools),
                    fontWeight = FontWeight.Bold
                )
            },
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                scrolledContainerColor = Color.Transparent
            ),
            actions = {
                GamepadActionBadge(topAction = true) {
                    IconButton(
                        onClick = onRefreshClick,
                        enabled = !isRefreshing,
                        modifier = Modifier.focusProperties { canFocus = false }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Refresh,
                            contentDescription = stringResource(R.string.tools_cd_refresh)
                        )
                    }
                }
            },
            scrollBehavior = scrollBehavior,
            windowInsets = WindowInsets(0, 0, 0, 0)
        )
    }
}

@Composable
fun ToolSubTopAppBar(
    title: String,
    onBack: () -> Unit,
    scrollBehavior: TopAppBarScrollBehavior,
    actions: @Composable RowScope.() -> Unit = {}
) {
    val colorScheme = MaterialTheme.colorScheme
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .gamepadNotFocusable()
            .appBarFade(colorScheme.surface, scrollBehavior.state.overlappedFraction)
            .statusBarsPadding()
    ) {
        TopAppBar(
            title = {
                Text(
                    text = title,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            },
            navigationIcon = {
                IconButton(
                    onClick = onBack,
                    modifier = Modifier.focusProperties { canFocus = false }
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = stringResource(R.string.cd_back)
                    )
                }
            },
            actions = actions,
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                scrolledContainerColor = Color.Transparent
            ),
            scrollBehavior = scrollBehavior,
            windowInsets = WindowInsets(0, 0, 0, 0)
        )
    }
}

@Composable
fun ToolSectionTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 16.dp, bottom = 8.dp)
    )
}

@Composable
fun ToolErrorCard(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    title: String = stringResource(R.string.tools_error_title)
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = scheme.errorContainer,
        contentColor = scheme.onErrorContainer
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.ErrorOutline,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
            }
            Text(
                text = message,
                style = MaterialTheme.typography.bodySmall
            )
            OutlinedButton(
                onClick = onRetry,
                modifier = Modifier.heightIn(min = 48.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.Refresh,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(stringResource(R.string.tools_retry))
            }
        }
    }
}

@Composable
fun ToolRebootBanner(
    onRebootClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = scheme.tertiaryContainer,
        contentColor = scheme.onTertiaryContainer
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.RestartAlt,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Text(
                    text = stringResource(R.string.tools_reboot_banner_title),
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold
                )
            }
            Text(
                text = stringResource(R.string.tools_reboot_banner_body),
                style = MaterialTheme.typography.bodySmall
            )
            FilledTonalButton(
                onClick = onRebootClick,
                modifier = Modifier.heightIn(min = 48.dp),
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = scheme.tertiary,
                    contentColor = scheme.onTertiary
                )
            ) {
                Icon(
                    imageVector = Icons.Rounded.RestartAlt,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(stringResource(R.string.tools_reboot_now))
            }
        }
    }
}

@Composable
fun ToolSearchField(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    OutlinedTextField(
        value = query,
        onValueChange = onQueryChange,
        placeholder = { Text(placeholder) },
        singleLine = true,
        textStyle = LocalTextStyle.current.copy(textDirection = TextDirection.Ltr),
        leadingIcon = {
            Icon(
                imageVector = Icons.Rounded.Search,
                contentDescription = null,
                tint = scheme.onSurfaceVariant
            )
        },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton(onClick = { onQueryChange("") }) {
                    Icon(
                        imageVector = Icons.Rounded.Clear,
                        contentDescription = stringResource(R.string.cd_clear)
                    )
                }
            }
        },
        shape = azShape(18.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = scheme.surfaceContainerLow,
            unfocusedContainerColor = scheme.surfaceContainerLow,
            focusedBorderColor = scheme.primary,
            unfocusedBorderColor = scheme.outlineVariant
        ),
        modifier = modifier.fillMaxWidth()
    )
}

@Composable
fun ToolEmptyState(
    message: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(22.dp),
        color = MaterialTheme.colorScheme.surfaceContainerLow
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center
            )
            if (actionLabel != null && onAction != null) {
                TextButton(
                    onClick = onAction,
                    modifier = Modifier.heightIn(min = 48.dp)
                ) {
                    Text(actionLabel)
                }
            }
        }
    }
}

@Composable
fun ToolBadgePill(
    text: String,
    color: Color,
    modifier: Modifier = Modifier
) {
    Surface(
        color = color.copy(alpha = 0.14f),
        shape = azShape(12.dp),
        modifier = modifier
    ) {
        Text(
            text = text,
            color = color,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp)
        )
    }
}
