/*
 * Copyright (C) 2026-2027 Zexshia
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

import zr.darkniusx.ui.theme.azShape

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SearchOff
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.JumpRow
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.SearchJump
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.GamepadShortcuts
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.appBarFade
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.ui.util.DebugUtils
import zr.darkniusx.ui.util.ConfigUtils
import zr.darkniusx.ui.util.getChipsetVendor
import zr.darkniusx.ui.viewmodel.SearchCapabilities
import zr.darkniusx.ui.viewmodel.SearchEntry
import zr.darkniusx.ui.viewmodel.SearchIndex
import zr.darkniusx.ui.viewmodel.SearchTab
import zr.darkniusx.ui.viewmodel.SearchTarget

private enum class SearchPhase { Prompt, NotFound, Results }

/** Searches only within [tab] and groups results by destination screen. */
@Composable
fun SearchScreen(
    navController: NavController,
    tab: SearchTab,
    onOpenPagerPage: (String) -> Unit = { navController.safePopBackStack() }
) {
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val focusRequester = remember { FocusRequester() }
    val listState = rememberLazyListState()
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val colorScheme = MaterialTheme.colorScheme
    val motionScheme = MaterialTheme.motionScheme
    var query by rememberSaveable { mutableStateOf("") }

    var capabilities by remember { mutableStateOf(SearchCapabilities()) }
    LaunchedEffect(Unit) {
        capabilities = withContext(Dispatchers.IO) {
            val bypassPath = ConfigUtils.load().standbyPath
            val maliCheck = Shell.cmd(
                "/data/adb/modules/DarkniusX/system/bin/darkniusx-profilesettings checkmalipath"
            ).exec().out.joinToString("").trim()
            val expStatus = DarkniusToolsRepository.experimentalStatus().getOrNull()
            SearchCapabilities(
                vendor = getChipsetVendor(context),
                fullMode = DebugUtils.isFullModeEnabled(),
                hasMaliGpu = maliCheck == "true",
                bypassSupported = bypassPath != "UNSUPPORTED" && bypassPath != "NEED_SETUP",
                experimentalGameSpoofer = expStatus?.gameSpoofer == true,
                experimentalThermalKiller = expStatus?.thermalKiller == true
            )
        }
    }

    val groupedEntries = remember(query, tab, capabilities) {
        SearchIndex.search(query, tab, capabilities) { context.getString(it) }
            .groupBy { it.group }
            .toList()
            .sortedBy { it.first.ordinal }
    }

    val phase = when {
        query.isBlank() -> SearchPhase.Prompt
        groupedEntries.isEmpty() -> SearchPhase.NotFound
        else -> SearchPhase.Results
    }

    // Clear focus and hide IME before popping so the keyboard does not linger over the screen behind.
    val dismissEditor = {
        keyboard?.hide()
        focusManager.clearFocus()
    }

    DisposableEffect(Unit) {
        onDispose { dismissEditor() }
    }

    BackHandler { dismissEditor(); navController.safePopBackStack() }

    RegisterGamepadActions(
        enabled = true,
        hasSearch = false,
        hasTopAction = false,
        onCloseOverlay = { false },
        onBack = {
            dismissEditor()
            navController.safePopBackStack()
            true
        },
        scrollState = listState,
    )

    LaunchedEffect(Unit) {
        // Wait one frame for the TextField to attach during nav transition; requesting focus earlier throws.
        withFrameNanos { }
        focusRequester.requestFocus()
    }

    val openEntry: (SearchEntry) -> Unit = { entry ->
        dismissEditor()
        // Record jump target before leaving so the destination underneath can scroll to it.
        SearchJump.request(entry.id)
        when (val target = entry.target) {
            // Pager targets pop back to the tab underneath rather than pushing a route.
            is SearchTarget.Pager -> onOpenPagerPage(target.route)
            is SearchTarget.Route -> navController.navigate(target.route)
            is SearchTarget.Nested -> {
                navController.navigate(target.parent) {
                    popUpTo(target.parent) { inclusive = false }
                }
                navController.navigate(target.route)
            }
        }
    }

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .appBarFade(colorScheme.surface, scrollBehavior.state.overlappedFraction)
                    .statusBarsPadding()
            ) {
                TopAppBar(
                    title = {
                        TextField(
                            value = query,
                            onValueChange = { query = it },
                            placeholder = {
                                Text(stringResource(R.string.search_in_tab, stringResource(tab.labelRes)))
                            },
                            singleLine = true,
                            leadingIcon = {
                                Icon(
                                    Icons.Rounded.Search,
                                    contentDescription = null,
                                    tint = colorScheme.onSurfaceVariant
                                )
                            },
                            trailingIcon = {
                                if (query.isNotEmpty()) {
                                    IconButton(
                                        onClick = { query = "" },
                                        modifier = Modifier.focusProperties { canFocus = false }
                                    ) {
                                        Icon(
                                            Icons.Default.Clear,
                                            contentDescription = stringResource(R.string.cd_clear)
                                        )
                                    }
                                }
                            },
                            shape = azShape(28.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(end = 12.dp)
                                .focusRequester(focusRequester),
                            textStyle = MaterialTheme.typography.bodyLarge,
                            colors = TextFieldDefaults.colors(
                                focusedContainerColor = colorScheme.surfaceContainerHighest,
                                unfocusedContainerColor = colorScheme.surfaceContainerHighest,
                                focusedIndicatorColor = Color.Transparent,
                                unfocusedIndicatorColor = Color.Transparent,
                                disabledIndicatorColor = Color.Transparent,
                                cursorColor = colorScheme.primary
                            )
                        )
                    },
                    navigationIcon = {
                        IconButton(
                            onClick = {
                                dismissEditor()
                                navController.safePopBackStack()
                            },
                            modifier = Modifier.focusProperties { canFocus = false }
                        ) {
                            Icon(
                                Icons.AutoMirrored.Filled.ArrowBack,
                                contentDescription = stringResource(R.string.cd_back)
                            )
                        }
                    },
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = Color.Transparent,
                        scrolledContainerColor = Color.Transparent
                    ),
                    scrollBehavior = scrollBehavior,
                    windowInsets = WindowInsets(0, 0, 0, 0)
                )
            }
        },
        contentColor = ScaffoldContentColor(),
        containerColor = ScaffoldContainerColor(colorScheme.surface)
    ) { innerPadding ->
        AnimatedContent(
            targetState = phase,
            transitionSpec = {
                when (targetState) {
                    SearchPhase.Results ->
                        (fadeIn(motionScheme.defaultEffectsSpec()) + slideInVertically(
                            animationSpec = motionScheme.defaultSpatialSpec(),
                            initialOffsetY = { it / 6 }
                        )) togetherWith fadeOut(motionScheme.defaultEffectsSpec())

                    SearchPhase.NotFound ->
                        (fadeIn(motionScheme.defaultEffectsSpec()) + scaleIn(
                            animationSpec = motionScheme.defaultSpatialSpec(),
                            initialScale = 0.85f
                        )) togetherWith fadeOut(motionScheme.defaultEffectsSpec())

                    SearchPhase.Prompt ->
                        fadeIn(motionScheme.defaultEffectsSpec()) togetherWith
                            fadeOut(motionScheme.defaultEffectsSpec())
                }
            },
            contentKey = { it },
            modifier = Modifier.fillMaxSize(),
            label = "searchPhase"
        ) { target ->
            when (target) {
                SearchPhase.Prompt -> SearchMessage(
                    icon = Icons.Rounded.Search,
                    text = stringResource(R.string.search_empty_state)
                )

                SearchPhase.NotFound -> SearchMessage(
                    icon = Icons.Rounded.SearchOff,
                    text = stringResource(R.string.search_no_results)
                )

                SearchPhase.Results -> LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .fillMaxSize()
                        .hazePageSource()
                        .gamepadScreenEntry(scopeKey = "subscreen:search"),
                    contentPadding = PaddingValues(
                        top = innerPadding.calculateTopPadding(),
                        start = 16.dp,
                        end = 16.dp,
                        bottom = 16.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                    )
                ) {
                    groupedEntries.forEach { (group, entries) ->
                        item(key = "group_${group.name}") {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .animateItem(
                                        fadeInSpec = motionScheme.defaultEffectsSpec(),
                                        fadeOutSpec = motionScheme.defaultEffectsSpec(),
                                        placementSpec = motionScheme.defaultSpatialSpec()
                                    )
                            ) {
                                Text(
                                    text = stringResource(group.labelRes),
                                    style = MaterialTheme.typography.labelLarge,
                                    color = colorScheme.primary,
                                    modifier = Modifier.padding(
                                        start = 16.dp,
                                        top = 16.dp,
                                        bottom = 8.dp
                                    )
                                )
                                ExpressiveList(
                                    content = entries.map { entry ->
                                        { SearchResultRow(entry = entry, onOpen = { openEntry(entry) }) }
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

@Composable
private fun SearchResultRow(entry: SearchEntry, onOpen: () -> Unit) {
    // Explicit types required because @Composable lambda types do not infer cleanly through if/let.
    val chevron: (@Composable () -> Unit)? =
        if (entry.target is SearchTarget.Route || entry.target is SearchTarget.Nested) {
            { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null) }
        } else null
    val summary: (@Composable () -> Unit)? =
        entry.summaryRes?.let { res -> { Text(stringResource(res)) } }

    ExpressiveListItem(
        onClick = onOpen,
        headlineContent = { Text(stringResource(entry.titleRes)) },
        supportingContent = summary,
        leadingContent = { LeadingIcon(icon = entry.icon) },
        trailingContent = chevron
    )
}

@Composable
private fun SearchMessage(icon: ImageVector, text: String) {
    Box(
        modifier = Modifier.fillMaxSize(),
        contentAlignment = Alignment.Center
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f),
                modifier = Modifier.size(64.dp)
            )
            Spacer(modifier = Modifier.height(16.dp))
            Text(
                text = text,
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}