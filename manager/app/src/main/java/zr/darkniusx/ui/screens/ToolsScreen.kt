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
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.BatterySaver
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.Cloud
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.HealthAndSafety
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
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
import androidx.compose.runtime.produceState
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
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.data.AppsListResponse
import zr.darkniusx.data.CleanerStatus
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DozeStatus
import zr.darkniusx.data.FlushStatus
import zr.darkniusx.data.FstrimStatus
import zr.darkniusx.data.LodStatus
import zr.darkniusx.data.SpoofStatus
import zr.darkniusx.data.ThermalStatus
import zr.darkniusx.ui.component.BackupRestoreBottomSheet
import zr.darkniusx.ui.component.ConfirmDialogHost
import zr.darkniusx.ui.component.CustomContentDialog
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.GamepadActionBadge
import zr.darkniusx.ui.component.HorizontalNav
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.LoadingDialogHost
import zr.darkniusx.ui.component.LocalIsCurrentPagerPage
import zr.darkniusx.ui.component.LocalMainPagerActive
import zr.darkniusx.ui.component.LocalPagerPageIndex
import zr.darkniusx.ui.component.NavDockAction
import zr.darkniusx.ui.component.PublishNavDockActions
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.RootAppDialog
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.appBarFade
import zr.darkniusx.ui.component.gamepadFocusOutline
import zr.darkniusx.ui.component.gamepadNotFocusable
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.component.isLandscapeNav
import zr.darkniusx.ui.component.navBarBottomClearance
import zr.darkniusx.ui.component.navBarEndClearance
import zr.darkniusx.ui.component.rememberConfirmDialog
import zr.darkniusx.ui.component.rememberDialogOrigin
import zr.darkniusx.ui.component.rememberLoadingDialog
import zr.darkniusx.ui.component.safeAreaStartInset
import zr.darkniusx.ui.mainscreens.ExpressiveTile
import zr.darkniusx.ui.navigation.rememberScopedStoreOwner
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.util.BackupManager
import zr.darkniusx.ui.util.ConfigUtils
import zr.darkniusx.ui.viewmodel.SearchTab
import zr.darkniusx.ui.viewmodel.ToolsViewModel
import zr.darkniusx.ui.viewmodel.TweakViewModel
import kotlin.math.roundToInt

@Composable
fun ToolsScreen(
    navController: NavController,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main")),
    tweakViewModel: TweakViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val scrollBehavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState())
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val listState = rememberLazyListState()
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val colorScheme = MaterialTheme.colorScheme
    val scaffoldColor = ScaffoldContainerColor(colorScheme.surface)

    var showBackupRestoreSheet by remember { mutableStateOf(false) }
    var requestHideBackupRestoreSheet by remember { mutableStateOf(false) }
    var showBackupOptionsDialog by remember { mutableStateOf(false) }
    var optBackupTweaks by remember { mutableStateOf(true) }
    var optBackupApplist by remember { mutableStateOf(true) }
    var optBackupTools by remember { mutableStateOf(true) }
    var showRestoreDialog by remember { mutableStateOf(false) }
    var pendingRestoreResult by remember { mutableStateOf<TweakViewModel.ValidationResult?>(null) }
    var optRestoreTweaks by remember { mutableStateOf(true) }
    var optRestoreApplist by remember { mutableStateOf(true) }
    var optRestoreTools by remember { mutableStateOf(true) }
    val backupOptionsOrigin = rememberDialogOrigin()
    val restoreDialogOrigin = rememberDialogOrigin()
    val loadingDialog = rememberLoadingDialog()
    val confirmDialog = rememberConfirmDialog(onConfirm = {}, onDismiss = {})

    val currentSocType by produceState("") {
        value = withContext(Dispatchers.IO) {
            ConfigUtils.load().socType?.toString().orEmpty()
        }
    }

    val createBackupLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        uri?.let {
            scope.launch {
                val success = loadingDialog.withLoading {
                    tweakViewModel.createConfigFileBackup(
                        context,
                        it,
                        optBackupTweaks,
                        optBackupApplist,
                        optBackupTools
                    )
                }
                snackbarHostState.showSnackbar(
                    context.getString(
                        if (success) R.string.dialog_backup_success else R.string.dialog_backup_fail
                    )
                )
            }
        }
    }

    val openRestoreLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        uri?.let {
            showBackupRestoreSheet = false
            scope.launch {
                loadingDialog.withLoading {
                    val result = tweakViewModel.validateAndRestoreFile(context, it)
                    if (result.isValid && result.data != null) {
                        pendingRestoreResult = result
                        optRestoreTweaks = result.hasTweaks
                        optRestoreApplist = result.hasApplist
                        optRestoreTools = result.hasTools
                        showRestoreDialog = true
                    } else {
                        confirmDialog.showConfirm(
                            context.getString(R.string.dialog_restore_fail_title),
                            result.message,
                            context.getString(android.R.string.ok),
                            null
                        )
                    }
                }
            }
        }
    }

    LoadingDialogHost(handle = loadingDialog)
    ConfirmDialogHost(handle = confirmDialog)

    val isCurrentPage = LocalIsCurrentPagerPage.current
    val isPagerActive = LocalMainPagerActive.current
    val pageIndex = LocalPagerPageIndex.current

    val isRefreshing = toolsViewModel.isRefreshingHub
    val hasLoadedOnce = toolsViewModel.hasLoadedHub

    // Prefetch tool summaries as soon as the main pager composes so Tools opens immediately without a loading gate.
    LaunchedEffect(Unit) {
        toolsViewModel.ensureHubLoaded(context)
    }

    LaunchedEffect(isCurrentPage) {
        if (isCurrentPage) {
            toolsViewModel.refreshHub(context)
        }
    }

    DisposableEffect(lifecycleOwner, isCurrentPage) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME && isCurrentPage && hasLoadedOnce) {
                toolsViewModel.refreshHub(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    RegisterGamepadActions(
        enabled = isCurrentPage && isPagerActive,
        hasSearch = true,
        isSearchOpen = false,
        onSearchToggle = { navController.navigate(SearchTab.Tools.searchRoute) },
        hasTopAction = true,
        onTopAction = { toolsViewModel.refreshHub(context) },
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
                    onSearchClick = { navController.navigate(SearchTab.Tools.searchRoute) },
                    onRefreshClick = { toolsViewModel.refreshHub(context) }
                )
            }
            PublishNavDockActions(
                listOf(
                    NavDockAction(
                        icon = Icons.Rounded.Refresh,
                        contentDescription = stringResource(R.string.tools_cd_refresh),
                        onClick = { toolsViewModel.refreshHub(context) },
                        topActionBadge = true
                    ),
                    NavDockAction(
                        icon = Icons.Rounded.Search,
                        contentDescription = stringResource(R.string.cd_search),
                        onClick = { navController.navigate(SearchTab.Tools.searchRoute) }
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
            if (hasLoadedOnce) {
                toolsViewModel.hubError?.let { errMsg ->
                    item {
                        Spacer(modifier = Modifier.height(12.dp))
                        ToolErrorCard(
                            title = stringResource(
                                if (toolsViewModel.hubPartialError) R.string.tools_partial_error_title
                                else R.string.tools_error_title
                            ),
                            message = errMsg,
                            onRetry = { toolsViewModel.refreshHub(context) }
                        )
                    }
                }
            }

            item {
                ToolSectionTitle(stringResource(R.string.tools_section_graphics_memory))
            }

            item {
                val lodValue = formatLodSummary(context, toolsViewModel.lodStatus)
                val flushValue = formatFlushSummary(context, toolsViewModel.flushStatus)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    ExpressiveTile(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Layers,
                        label = stringResource(R.string.tools_tile_lod),
                        value = lodValue,
                        highlight = toolsViewModel.lodStatus?.effectiveActive == true,
                        showArrow = true,
                        isLoading = false,
                        focusKey = "tools.lod",
                        horizontalNav = HorizontalNav.BLOCK_LEFT,
                        onClick = { navController.navigate("tools/lod") }
                    )
                    ExpressiveTile(
                        modifier = Modifier.weight(1f),
                        icon = Icons.Rounded.Memory,
                        label = stringResource(R.string.tools_tile_flush),
                        value = flushValue,
                        highlight = toolsViewModel.flushStatus?.lastFlush != null,
                        showArrow = true,
                        isLoading = false,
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
                val cleanerSummary = formatCleanerSummary(context, toolsViewModel.cleanerStatus)
                val fstrimSummary = formatFstrimSummary(context, toolsViewModel.fstrimStatus)
                val dozeSummary = formatDozeSummary(context, toolsViewModel.dozeStatus)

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
                val appsSummary = formatAppsSummary(context, toolsViewModel.appsResponse)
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

            val showGameSpoofer = toolsViewModel.experimentalStatus?.gameSpoofer == true
            val showThermalKiller = toolsViewModel.experimentalStatus?.thermalKiller == true
            if (showGameSpoofer || showThermalKiller) {
                item {
                    ToolSectionTitle(stringResource(R.string.tools_section_experimental))
                }

                item {
                    ExpressiveList(
                        content = buildList {
                            if (showGameSpoofer) {
                                val spoofSummary = formatSpoofSummary(context, toolsViewModel.spoofStatus)
                                add {
                                    ExpressiveListItem(
                                        onClick = { navController.navigate("tools/spoof") },
                                        focusKey = "tools.spoof",
                                        headlineContent = {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                                            ) {
                                                Text(stringResource(R.string.tools_item_spoof))
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_badge),
                                                    color = colorScheme.tertiary
                                                )
                                            }
                                        },
                                        supportingContent = { Text(spoofSummary) },
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.Devices,
                                                contentDescription = stringResource(R.string.tools_item_spoof)
                                            )
                                        },
                                        trailingContent = {
                                            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                        }
                                    )
                                }
                            }
                            if (showThermalKiller) {
                                val thermalSummary = formatThermalSummary(context, toolsViewModel.thermalStatus)
                                add {
                                    ExpressiveListItem(
                                        onClick = { navController.navigate("tools/thermal") },
                                        focusKey = "tools.thermal",
                                        headlineContent = {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                                            ) {
                                                Text(
                                                    text = stringResource(R.string.tools_item_thermal),
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                    modifier = Modifier.weight(1f, fill = false)
                                                )
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_badge),
                                                    color = colorScheme.tertiary
                                                )
                                            }
                                        },
                                        supportingContent = { Text(thermalSummary) },
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.LocalFireDepartment,
                                                contentDescription = stringResource(R.string.tools_item_thermal)
                                            )
                                        },
                                        trailingContent = {
                                            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                        }
                                    )
                                }
                            }
                        }
                    )
                }
            }

            item {
                ToolSectionTitle(stringResource(R.string.tools_section_system))
            }

            item {
                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                onClick = { navController.navigate("tools/diagnostics") },
                                focusKey = "tools.diagnostics",
                                headlineContent = { Text(stringResource(R.string.diag_title)) },
                                supportingContent = { Text(stringResource(R.string.diag_menu_desc)) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.HealthAndSafety,
                                        contentDescription = stringResource(R.string.diag_title)
                                    )
                                },
                                trailingContent = {
                                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { showBackupRestoreSheet = true },
                                focusKey = "tools.backup",
                                headlineContent = { Text(stringResource(R.string.tools_item_unified_backup)) },
                                supportingContent = { Text(stringResource(R.string.tools_item_unified_backup_desc)) },
                                leadingContent = {
                                    LeadingIcon(
                                        icon = Icons.Rounded.Cloud,
                                        contentDescription = stringResource(R.string.tools_item_unified_backup)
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

    RootAppDialog {
        BackupRestoreBottomSheet(
            show = showBackupRestoreSheet,
            onDismiss = {
                showBackupRestoreSheet = false
                requestHideBackupRestoreSheet = false
            },
            onBackup = {
                showBackupRestoreSheet = false
                requestHideBackupRestoreSheet = false
                showBackupOptionsDialog = true
            },
            onRestore = {
                openRestoreLauncher.launch(arrayOf("application/octet-stream", "*/*"))
            },
            externalHideRequest = requestHideBackupRestoreSheet,
            onExternalHideConsumed = { requestHideBackupRestoreSheet = false }
        )
    }

    RootAppDialog {
        CustomContentDialog(
            visible = showBackupOptionsDialog,
            title = context.getString(R.string.dialog_backup_options_title),
            origin = backupOptionsOrigin.origin,
            confirmText = context.getString(R.string.dialog_backup_options_confirm),
            confirmEnabled = optBackupTweaks || optBackupApplist || optBackupTools,
            onDismiss = { showBackupOptionsDialog = false },
            onConfirm = {
                showBackupOptionsDialog = false
                val sdf = java.text.SimpleDateFormat("ddMMyyyy_HHmmss", java.util.Locale.getDefault())
                val timestamp = sdf.format(java.util.Date())
                createBackupLauncher.launch("DarkniusXConfig_Backup_$timestamp.zx")
            }
        ) {
            Column {
                Text(
                    text = stringResource(R.string.str_select_the_configurations_you),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .gamepadFocusOutline(
                            shape = RoundedCornerShape(12.dp),
                            focusKey = "tools.backup.tweaks",
                            onActivate = { optBackupTweaks = !optBackupTweaks }
                        )
                        .clickable { optBackupTweaks = !optBackupTweaks }
                ) {
                    Checkbox(checked = optBackupTweaks, onCheckedChange = { optBackupTweaks = it })
                    Text(stringResource(R.string.str_tweak_configuration_settings), color = MaterialTheme.colorScheme.onSurface)
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .gamepadFocusOutline(
                            shape = RoundedCornerShape(12.dp),
                            focusKey = "tools.backup.applist",
                            onActivate = { optBackupApplist = !optBackupApplist }
                        )
                        .clickable { optBackupApplist = !optBackupApplist }
                ) {
                    Checkbox(checked = optBackupApplist, onCheckedChange = { optBackupApplist = it })
                    Text(stringResource(R.string.str_per_app_applist_settings), color = MaterialTheme.colorScheme.onSurface)
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .fillMaxWidth()
                        .gamepadFocusOutline(
                            shape = RoundedCornerShape(12.dp),
                            focusKey = "tools.backup.tools",
                            onActivate = { optBackupTools = !optBackupTools }
                        )
                        .clickable { optBackupTools = !optBackupTools }
                ) {
                    Checkbox(checked = optBackupTools, onCheckedChange = { optBackupTools = it })
                    Text(stringResource(R.string.str_tools_configuration_settings), color = MaterialTheme.colorScheme.onSurface)
                }
            }
        }
    }

    RootAppDialog {
        CustomContentDialog(
            visible = showRestoreDialog,
            title = context.getString(R.string.str_restore_configuration),
            origin = restoreDialogOrigin.origin,
            confirmText = context.getString(R.string.dialog_restore_confirm),
            confirmEnabled = pendingRestoreResult?.let { result ->
                val isSocMismatch = result.socType != currentSocType
                (optRestoreTweaks && !isSocMismatch) || optRestoreApplist || optRestoreTools
            } ?: false,
            onDismiss = { showRestoreDialog = false },
            onConfirm = {
                showRestoreDialog = false
                pendingRestoreResult?.let { result ->
                    val dataToRestore = result.data
                    val isSocMismatch = result.socType != currentSocType
                    if (dataToRestore != null) {
                        scope.launch {
                            loadingDialog.withLoading {
                                tweakViewModel.applyRestoreData(
                                    context,
                                    dataToRestore,
                                    optRestoreTweaks && !isSocMismatch,
                                    optRestoreApplist,
                                    optRestoreTools
                                )
                                tweakViewModel.loadAllConfiguration(context)
                            }
                            toolsViewModel.refreshHub(context)
                            snackbarHostState.showSnackbar(context.getString(R.string.gamespace_restore_success))
                        }
                    }
                }
            }
        ) {
            pendingRestoreResult?.let { result ->
                val socName = BackupManager.getSocName(context, result.socType)
                val isSocMismatch = result.socType != currentSocType
                Column {
                    Text(
                        text = stringResource(R.string.str_backup_content_detected_select),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(8.dp))
                    if (isSocMismatch && result.hasTweaks) {
                        Text(
                            stringResource(R.string.str_warning_backup_is_for_socname, socName),
                            color = MaterialTheme.colorScheme.error,
                            style = MaterialTheme.typography.bodySmall
                        )
                        Spacer(Modifier.height(8.dp))
                    }
                    if (result.hasTweaks) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .gamepadFocusOutline(
                                    shape = RoundedCornerShape(12.dp),
                                    focusKey = "tools.restore.tweaks",
                                    onActivate = { if (!isSocMismatch) optRestoreTweaks = !optRestoreTweaks }
                                )
                                .clickable { if (!isSocMismatch) optRestoreTweaks = !optRestoreTweaks }
                        ) {
                            Checkbox(
                                checked = optRestoreTweaks && !isSocMismatch,
                                onCheckedChange = { if (!isSocMismatch) optRestoreTweaks = it },
                                enabled = !isSocMismatch
                            )
                            Text(
                                stringResource(R.string.str_tweak_configuration_settings),
                                color = if (isSocMismatch) MaterialTheme.colorScheme.outline else MaterialTheme.colorScheme.onSurface
                            )
                        }
                    }
                    if (result.hasApplist) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .gamepadFocusOutline(
                                    shape = RoundedCornerShape(12.dp),
                                    focusKey = "tools.restore.applist",
                                    onActivate = { optRestoreApplist = !optRestoreApplist }
                                )
                                .clickable { optRestoreApplist = !optRestoreApplist }
                        ) {
                            Checkbox(checked = optRestoreApplist, onCheckedChange = { optRestoreApplist = it })
                            Text(stringResource(R.string.str_per_app_applist_settings), color = MaterialTheme.colorScheme.onSurface)
                        }
                    }
                    if (result.hasTools) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .gamepadFocusOutline(
                                    shape = RoundedCornerShape(12.dp),
                                    focusKey = "tools.restore.tools",
                                    onActivate = { optRestoreTools = !optRestoreTools }
                                )
                                .clickable { optRestoreTools = !optRestoreTools }
                        ) {
                            Checkbox(checked = optRestoreTools, onCheckedChange = { optRestoreTools = it })
                            Text(stringResource(R.string.str_tools_configuration_settings), color = MaterialTheme.colorScheme.onSurface)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ToolsTopAppBar(
    scrollBehavior: TopAppBarScrollBehavior,
    isRefreshing: Boolean,
    onSearchClick: () -> Unit,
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
                GamepadActionBadge(topAction = false) {
                    IconButton(
                        onClick = onSearchClick,
                        modifier = Modifier.focusProperties { canFocus = false }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Search,
                            contentDescription = stringResource(R.string.cd_search)
                        )
                    }
                }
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
