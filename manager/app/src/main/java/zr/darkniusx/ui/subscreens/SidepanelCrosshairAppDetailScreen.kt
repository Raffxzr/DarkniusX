/*
 * Copyright (C) 2026-2027 Zexshia
 * Modified by Raffxzr for DarkniusX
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

@file:OptIn(ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.subscreens

import android.content.Context
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import zr.darkniusx.R
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.sidepanel.RogCrosshairColorAndOutlineSection
import zr.darkniusx.ui.sidepanel.RogCrosshairCustomLayersSection
import zr.darkniusx.ui.sidepanel.RogCrosshairGeometrySliders
import zr.darkniusx.ui.sidepanel.RogCrosshairPositionPad
import zr.darkniusx.ui.sidepanel.RogCrosshairPreset
import zr.darkniusx.ui.sidepanel.RogCrosshairPresetGrid
import zr.darkniusx.ui.sidepanel.RogCrosshairPreviewStage
import zr.darkniusx.ui.sidepanel.SidePanelCrosshairState
import zr.darkniusx.ui.sidepanel.ZXSidePanelConfigStore
import zr.darkniusx.ui.theme.azShape

@Composable
fun SidepanelCrosshairAppDetailScreen(
    navController: NavController,
    packageName: String
) {
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    val isLandscape = configuration.orientation == android.content.res.Configuration.ORIENTATION_LANDSCAPE
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val listState = rememberLazyListState()
    val rightListState = rememberLazyListState()
    val prefs = remember(context) { context.getSharedPreferences("settings", Context.MODE_PRIVATE) }
    val appLabel = remember(packageName) { ZXSidePanelConfigStore.resolveAppLabel(context, packageName) }
    var ch by remember(packageName) {
        mutableStateOf(ZXSidePanelConfigStore.loadPerAppCrosshairConfig(prefs, packageName))
    }

    fun updateCh(transform: (SidePanelCrosshairState) -> SidePanelCrosshairState) {
        val next = transform(ch)
        ch = next
        ZXSidePanelConfigStore.savePerAppCrosshairConfig(prefs, packageName, next)
    }

    fun toggleLayer(key: String) {
        updateCh { cur ->
            when (key) {
                "showDot" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showDot = !cur.showDot, enabled = true)
                "showCross" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showCross = !cur.showCross, enabled = true)
                "showCircle" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showCircle = !cur.showCircle, enabled = true)
                "showAngle" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showAngle = !cur.showAngle, enabled = true)
                else -> cur
            }
        }
    }

    val scheme = MaterialTheme.colorScheme
    val animatedContentAlpha by animateFloatAsState(
        targetValue = if (ch.enabled) 1f else 0.48f,
        animationSpec = tween(durationMillis = 260),
        label = "CrosshairDetailContentAlpha"
    )

    RegisterGamepadActions(
        enabled = true,
        onBack = { navController.safePopBackStack(); true },
        scrollState = if (isLandscape) rightListState else listState
    )

    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = {
            AboutTopAppBar(
                title = appLabel,
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior
            )
        },
        contentColor = ScaffoldContentColor(),
        containerColor = ScaffoldContainerColor(MaterialTheme.colorScheme.surface)
    ) { innerPadding ->
        val bottomPad = 24.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
        val preview: @Composable () -> Unit = {
            RogCrosshairPreviewStage(
                crosshair = ch,
                compact = false
            )
        }

        val detailItems: LazyListScope.() -> Unit = {
            item {
                val heroBg by animateColorAsState(
                    targetValue = if (ch.enabled) scheme.primaryContainer else scheme.surfaceContainerLow,
                    animationSpec = tween(220),
                    label = "EnableCrosshairBg"
                )
                val heroTitleColor by animateColorAsState(
                    targetValue = if (ch.enabled) scheme.onPrimaryContainer else scheme.onSurface,
                    animationSpec = tween(220),
                    label = "EnableCrosshairTitle"
                )
                val heroSubColor by animateColorAsState(
                    targetValue = if (ch.enabled) scheme.onPrimaryContainer.copy(alpha = 0.78f) else scheme.onSurfaceVariant,
                    animationSpec = tween(220),
                    label = "EnableCrosshairSub"
                )
                val iconBg by animateColorAsState(
                    targetValue = if (ch.enabled) scheme.primary.copy(alpha = 0.16f) else scheme.surfaceContainerHigh,
                    animationSpec = tween(220),
                    label = "EnableCrosshairIconBg"
                )
                Surface(
                    shape = azShape(22.dp),
                    color = heroBg,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(azShape(22.dp))
                        .clickable { updateCh { it.copy(enabled = !it.enabled) } }
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Surface(
                            shape = azShape(14.dp),
                            color = iconBg,
                            modifier = Modifier.size(42.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    imageVector = Icons.Rounded.MyLocation,
                                    contentDescription = null,
                                    tint = heroTitleColor,
                                    modifier = Modifier.size(22.dp)
                                )
                            }
                        }
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = stringResource(R.string.crosshair_enable_title),
                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                                color = heroTitleColor,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = stringResource(R.string.crosshair_enable_desc, appLabel),
                                style = MaterialTheme.typography.bodySmall,
                                color = heroSubColor,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        Switch(
                            checked = ch.enabled,
                            onCheckedChange = { v -> updateCh { it.copy(enabled = v) } },
                            thumbContent = {
                                Icon(
                                    imageVector = if (ch.enabled) Icons.Rounded.Check else Icons.Rounded.Close,
                                    contentDescription = null,
                                    modifier = Modifier.size(SwitchDefaults.IconSize)
                                )
                            }
                        )
                    }
                }
            }

            item {
                CrosshairSectionLabel(stringResource(R.string.crosshair_presets_title))
                Surface(
                    shape = azShape(22.dp),
                    color = scheme.surfaceContainerLow,
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(animatedContentAlpha)
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        RogCrosshairPresetGrid(
                            crosshair = ch,
                            enabled = ch.enabled,
                            compact = false,
                            onSelectPreset = { preset ->
                                updateCh { it.copy(style = preset.id, enabled = true) }
                            }
                        )
                        RogCrosshairCustomLayersSection(
                            crosshair = ch,
                            enabled = ch.enabled,
                            compact = false,
                            onToggleLayer = { toggleLayer(it) }
                        )
                    }
                }
            }

            item {
                CrosshairSectionLabel(stringResource(R.string.crosshair_reticle_color))
                Surface(
                    shape = azShape(22.dp),
                    color = scheme.surfaceContainerLow,
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(animatedContentAlpha)
                ) {
                    Box(modifier = Modifier.padding(14.dp)) {
                        RogCrosshairColorAndOutlineSection(
                            crosshair = ch,
                            enabled = ch.enabled,
                            compact = false,
                            onSelectColor = { hex -> updateCh { it.copy(colorHex = hex, enabled = true) } },
                            onToggleOutline = { updateCh { it.copy(outline = !it.outline) } }
                        )
                    }
                }
            }

            item {
                Surface(
                    shape = azShape(22.dp),
                    color = scheme.surfaceContainerLow,
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(animatedContentAlpha)
                ) {
                    Box(modifier = Modifier.padding(16.dp)) {
                        RogCrosshairPositionPad(
                            crosshair = ch,
                            enabled = ch.enabled,
                            compact = false,
                            onNudge = { dx, dy ->
                                updateCh {
                                    it.copy(
                                        offsetX = (it.offsetX + dx).coerceIn(-120, 120),
                                        offsetY = (it.offsetY + dy).coerceIn(-120, 120)
                                    )
                                }
                            },
                            onResetOffset = { updateCh { it.copy(offsetX = 0, offsetY = 0) } }
                        )
                    }
                }
            }

            item {
                Surface(
                    shape = azShape(22.dp),
                    color = scheme.surfaceContainerLow,
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(animatedContentAlpha)
                ) {
                    Box(modifier = Modifier.padding(16.dp)) {
                        RogCrosshairGeometrySliders(
                            crosshair = ch,
                            enabled = ch.enabled,
                            compact = false,
                            onSizeChange = { v -> updateCh { it.copy(size = v.coerceIn(12f, 64f)) } },
                            onThicknessChange = { v -> updateCh { it.copy(thickness = v.coerceIn(1f, 6f)) } },
                            onGapChange = { v -> updateCh { it.copy(gap = v.coerceIn(0f, 24f)) } },
                            onOpacityChange = { v -> updateCh { it.copy(opacity = v.coerceIn(25, 100)) } },
                            onResetGeometry = {
                                updateCh { it.copy(size = 28f, thickness = 2.5f, gap = 6f, opacity = 95) }
                            }
                        )
                    }
                }
            }
        }

        if (isLandscape) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .weight(0.42f)
                        .fillMaxHeight()
                        .hazePageSource(),
                    contentPadding = PaddingValues(
                        top = innerPadding.calculateTopPadding(),
                        bottom = bottomPad
                    ),
                    verticalArrangement = Arrangement.Center
                ) {
                    item { preview() }
                }

                LazyColumn(
                    state = rightListState,
                    modifier = Modifier
                        .weight(0.58f)
                        .fillMaxHeight()
                        .hazePageSource()
                        .gamepadScreenEntry(scopeKey = "subscreen:sidepanel_crosshair_app_detail"),
                    contentPadding = PaddingValues(
                        top = innerPadding.calculateTopPadding(),
                        bottom = bottomPad
                    ),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    detailItems()
                }
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .fillMaxSize()
                    .hazePageSource()
                    .gamepadScreenEntry(scopeKey = "subscreen:sidepanel_crosshair_app_detail"),
                contentPadding = PaddingValues(
                    top = innerPadding.calculateTopPadding() + 8.dp,
                    start = 16.dp,
                    end = 16.dp,
                    bottom = bottomPad
                ),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                item { preview() }
                detailItems()
            }
        }
    }
}

@Composable
private fun CrosshairSectionLabel(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.titleSmall,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(start = 10.dp, bottom = 6.dp, top = 4.dp)
    )
}
