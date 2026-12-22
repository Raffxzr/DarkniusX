/*
 * Copyright (C) 2026-2027 Zexshia
 * Modified by Raffxzr for DarkniusX
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.subscreens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.Science
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.ExperimentalStatus
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.navigation.rememberScopedStoreOwner
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolBadgePill
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.viewmodel.ToolsViewModel

@Composable
fun ExperimentalScreen(
    navController: NavController,
    toolsViewModel: ToolsViewModel = viewModel(viewModelStoreOwner = rememberScopedStoreOwner(navController, "main"))
) {
    val context = LocalContext.current
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val listState = rememberLazyListState()
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val toggleMutex = remember { Mutex() }
    val scheme = MaterialTheme.colorScheme

    var expStatus by remember { mutableStateOf(toolsViewModel.experimentalStatus ?: ExperimentalStatus()) }

    LaunchedEffect(Unit) {
        val loaded = withContext(Dispatchers.IO) { DarkniusToolsRepository.experimentalStatus() }
        loaded.onSuccess { status ->
            expStatus = status
            toolsViewModel.updateExperimental(status)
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

    fun toggleGameSpoofer(target: Boolean) {
        val previous = expStatus
        val optimistic = previous.copy(gameSpoofer = target)
        expStatus = optimistic
        toolsViewModel.updateExperimental(optimistic)
        scope.launch {
            val feedbackMessage = toggleMutex.withLock {
                val res = DarkniusToolsRepository.experimentalSet("game_spoofer", target)
                res.fold(
                    onSuccess = { updated ->
                        expStatus = updated
                        toolsViewModel.updateExperimental(updated)
                        if (updated.gameSpoofer) {
                            withContext(Dispatchers.IO) { DarkniusToolsRepository.spoofStatus() }
                                .onSuccess { toolsViewModel.updateSpoof(it) }
                        }
                        context.getString(
                            if (updated.gameSpoofer) R.string.exp_game_spoofer_enabled_snackbar
                            else R.string.exp_game_spoofer_disabled_snackbar
                        )
                    },
                    onFailure = { err ->
                        expStatus = previous
                        toolsViewModel.updateExperimental(previous)
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    }
                )
            }
            snackbarHostState.currentSnackbarData?.dismiss()
            snackbarHostState.showSnackbar(feedbackMessage)
        }
    }

    fun toggleThermalKiller(target: Boolean) {
        val previous = expStatus
        val optimistic = previous.copy(thermalKiller = target)
        expStatus = optimistic
        toolsViewModel.updateExperimental(optimistic)
        scope.launch {
            val feedbackMessage = toggleMutex.withLock {
                val res = DarkniusToolsRepository.experimentalSet("thermal_killer", target)
                res.fold(
                    onSuccess = { updated ->
                        expStatus = updated
                        toolsViewModel.updateExperimental(updated)
                        if (updated.thermalKiller) {
                            withContext(Dispatchers.IO) { DarkniusToolsRepository.thermalStatus() }
                                .onSuccess { toolsViewModel.updateThermal(it) }
                        }
                        context.getString(
                            if (updated.thermalKiller) R.string.exp_thermal_killer_enabled_snackbar
                            else R.string.exp_thermal_killer_disabled_snackbar
                        )
                    },
                    onFailure = { err ->
                        val reverted = expStatus.copy(thermalKiller = previous.thermalKiller)
                        expStatus = reverted
                        toolsViewModel.updateExperimental(reverted)
                        err.message ?: context.getString(R.string.tools_status_unknown)
                    }
                )
            }
            snackbarHostState.currentSnackbarData?.dismiss()
            snackbarHostState.showSnackbar(feedbackMessage)
        }
    }

    Box(modifier = Modifier.fillMaxSize()) {
        Scaffold(
            modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
            topBar = {
                AboutTopAppBar(
                    title = stringResource(R.string.section_experimental),
                    onBack = { navController.safePopBackStack() },
                    scrollBehavior = scrollBehavior
                )
            },
            snackbarHost = { ZenithSnackbarHost(snackbarHostState) },
            contentColor = ScaffoldContentColor(),
            containerColor = ScaffoldContainerColor(scheme.surface)
        ) { innerPadding ->
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .fillMaxSize()
                    .hazePageSource()
                    .gamepadScreenEntry(scopeKey = "subscreen:experimental"),
                contentPadding = PaddingValues(
                    top = innerPadding.calculateTopPadding() + 12.dp,
                    start = 16.dp,
                    end = 16.dp,
                    bottom = 24.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                ),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                item {
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = azShape(24.dp),
                        color = scheme.tertiaryContainer,
                        contentColor = scheme.onTertiaryContainer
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
                                    imageVector = Icons.Rounded.Science,
                                    contentDescription = null,
                                    modifier = Modifier.size(22.dp)
                                )
                                Text(
                                    text = stringResource(R.string.exp_banner_title),
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                            Text(
                                text = stringResource(R.string.exp_banner_body),
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                    }
                }

                item {
                    ExpressiveList(
                        content = listOf(
                            {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    ExpressiveListItem(
                                        onClick = { toggleGameSpoofer(!expStatus.gameSpoofer) },
                                        focusKey = "experimental.game_spoofer",
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.Devices,
                                                contentDescription = stringResource(R.string.exp_game_spoofer_title)
                                            )
                                        },
                                        headlineContent = {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                                            ) {
                                                Text(stringResource(R.string.exp_game_spoofer_title))
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_badge),
                                                    color = scheme.tertiary
                                                )
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_game_spoofer_badge_zygisk),
                                                    color = scheme.primary
                                                )
                                            }
                                        },
                                        supportingContent = {
                                            Text(stringResource(R.string.exp_game_spoofer_desc))
                                        },
                                        trailingContent = {
                                            Switch(
                                                checked = expStatus.gameSpoofer,
                                                onCheckedChange = { toggleGameSpoofer(it) }
                                            )
                                        }
                                    )

                                    AnimatedVisibility(visible = expStatus.gameSpoofer) {
                                        Box(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(start = 16.dp, end = 16.dp, bottom = 14.dp)
                                        ) {
                                            FilledTonalButton(
                                                onClick = { navController.navigate("tools/spoof") },
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .heightIn(min = 48.dp)
                                            ) {
                                                Text(stringResource(R.string.exp_game_spoofer_open))
                                                Spacer(modifier = Modifier.width(6.dp))
                                                Icon(
                                                    imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                                    contentDescription = null,
                                                    modifier = Modifier.size(18.dp)
                                                )
                                            }
                                        }
                                    }
                                }
                            },
                            {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    ExpressiveListItem(
                                        onClick = { toggleThermalKiller(!expStatus.thermalKiller) },
                                        focusKey = "experimental.thermal_killer",
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.LocalFireDepartment,
                                                contentDescription = stringResource(R.string.exp_thermal_killer_title)
                                            )
                                        },
                                        headlineContent = {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                                            ) {
                                                Text(
                                                    text = stringResource(R.string.exp_thermal_killer_title),
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                    modifier = Modifier.weight(1f, fill = false)
                                                )
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_badge),
                                                    color = scheme.tertiary
                                                )
                                                ToolBadgePill(
                                                    text = stringResource(R.string.exp_thermal_killer_badge_thermal),
                                                    color = scheme.error
                                                )
                                            }
                                        },
                                        supportingContent = {
                                            Text(stringResource(R.string.exp_thermal_killer_desc))
                                        },
                                        trailingContent = {
                                            Switch(
                                                checked = expStatus.thermalKiller,
                                                onCheckedChange = { toggleThermalKiller(it) }
                                            )
                                        }
                                    )

                                    AnimatedVisibility(visible = expStatus.thermalKiller) {
                                        Box(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(start = 16.dp, end = 16.dp, bottom = 14.dp)
                                        ) {
                                            FilledTonalButton(
                                                onClick = { navController.navigate("tools/thermal") },
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .heightIn(min = 48.dp)
                                            ) {
                                                Text(stringResource(R.string.exp_thermal_killer_open))
                                                Spacer(modifier = Modifier.width(6.dp))
                                                Icon(
                                                    imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                                    contentDescription = null,
                                                    modifier = Modifier.size(18.dp)
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        )
                    )
                }
            }
        }
    }
}
