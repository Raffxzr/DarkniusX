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

private fun formatThermalSummary(context: Context, status: ThermalStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val runtime = status.runtime
    if (runtime.safetyTripped) {
        val trippedTemp = runtime.safetyTrippedTempC ?: runtime.batteryTempC
        return if (trippedTemp != null) {
            context.getString(R.string.tools_status_thermal_safety_cutoff_temp, trippedTemp.roundToInt())
        } else {
            context.getString(R.string.tools_status_thermal_safety_cutoff)
        }
    }
    if (runtime.safetySensorUnavailable) {
        return context.getString(R.string.tools_status_thermal_sensor_blocked)
    }
    if (runtime.engaged) {
        val battTemp = runtime.batteryTempC
        return if (battTemp != null) {
            context.getString(R.string.tools_status_thermal_active_temp, battTemp.roundToInt())
        } else {
            context.getString(R.string.tools_status_thermal_active)
        }
    }
    return when (status.config.mode) {
        "auto" -> {
            val count = status.config.packages.size
            if (count > 0) {
                context.getString(R.string.tools_status_thermal_auto_apps, count)
            } else {
                context.getString(R.string.tools_status_thermal_auto_none)
            }
        }
        "static" -> context.getString(R.string.tools_status_thermal_static_idle)
        else -> context.getString(R.string.tools_status_thermal_off)
    }
}

private fun formatSpoofSummary(context: Context, status: SpoofStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    if (!status.zygisk.detected) {
        return context.getString(R.string.tools_status_spoof_no_zygisk)
    }
    if (status.zygisk.rebootRequired) {
        return context.getString(R.string.tools_status_spoof_reboot)
    }
    val provider = DarkniusToolsRepository.formatZygiskProviderName(status.zygisk.provider)
    return if (status.activeCount > 0) {
        context.getString(R.string.tools_status_spoof_active, provider, status.activeCount)
    } else {
        context.getString(R.string.tools_status_spoof_active_none, provider)
    }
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
    modifier: Modifier = Modifier,
    title: String = stringResource(R.string.tools_reboot_banner_title),
    body: String = stringResource(R.string.tools_reboot_banner_body)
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
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold
                )
            }
            Text(
                text = body,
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
