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

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BlurOn
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Science
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.WaterDrop
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import dev.chrisbanes.haze.hazeSource
import dev.chrisbanes.haze.rememberHazeState
import kotlinx.coroutines.launch
import zr.darkniusx.R
import zr.darkniusx.ui.component.ExpressiveList
import zr.darkniusx.ui.component.ExpressiveListItem
import zr.darkniusx.ui.component.JumpRow
import zr.darkniusx.ui.component.LeadingIcon
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.component.ScaffoldContainerColor
import zr.darkniusx.ui.component.ScaffoldContentColor
import zr.darkniusx.ui.component.ZenithSnackbarHost
import zr.darkniusx.ui.component.gamepadFocusOutline
import zr.darkniusx.ui.component.gamepadScreenEntry
import zr.darkniusx.ui.component.hazePageSource
import zr.darkniusx.ui.component.searchJumpTarget
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolBadgePill
import zr.darkniusx.ui.theme.PREF_EXPERIMENTAL_LIQUID_GLASS
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.isReducedMotionEnabled
import zr.darkniusx.ui.theme.liquidGlassAmbientBackdrop
import zr.darkniusx.ui.theme.liquidGlassCard
import zr.darkniusx.ui.theme.liquidGlassChrome
import zr.darkniusx.ui.theme.liquidGlassLens
import zr.darkniusx.ui.theme.liquidGlassPressScale
import zr.darkniusx.ui.theme.rememberLiquidPressBloom
import zr.darkniusx.ui.theme.supportsLiquidGlassAgsl
import kotlin.math.abs
import kotlin.math.roundToInt

private val EXP_ROW_ITEMS: Map<String, Int> = mapOf(
    "settings.experimental_liquid_glass" to 2
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ExperimentalScreen(
    navController: NavController
) {
    val context = LocalContext.current
    val settingsPrefs = remember(context) {
        context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    }
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    val listState = rememberLazyListState()
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val scheme = MaterialTheme.colorScheme

    val jumpPulse = listState.searchJumpTarget(
        owns = { it.startsWith("settings.experimental_") },
        indexOf = { id -> EXP_ROW_ITEMS[id] }
    )

    var isLiquidGlassEnabled by remember {
        mutableStateOf(settingsPrefs.getBoolean(PREF_EXPERIMENTAL_LIQUID_GLASS, false))
    }

    DisposableEffect(settingsPrefs) {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { prefs, key ->
            if (key == PREF_EXPERIMENTAL_LIQUID_GLASS) {
                isLiquidGlassEnabled = prefs.getBoolean(PREF_EXPERIMENTAL_LIQUID_GLASS, false)
            }
        }
        settingsPrefs.registerOnSharedPreferenceChangeListener(listener)
        onDispose { settingsPrefs.unregisterOnSharedPreferenceChangeListener(listener) }
    }

    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState
    )

    fun toggleLiquidGlass(target: Boolean) {
        isLiquidGlassEnabled = target
        settingsPrefs.edit().putBoolean(PREF_EXPERIMENTAL_LIQUID_GLASS, target).apply()
        scope.launch {
            snackbarHostState.currentSnackbarData?.dismiss()
            snackbarHostState.showSnackbar(
                context.getString(
                    if (target) R.string.exp_liquid_glass_enabled_snackbar
                    else R.string.exp_liquid_glass_disabled_snackbar
                )
            )
        }
    }

    val agslSupported = remember { supportsLiquidGlassAgsl() }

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
                    LiquidGlassInteractivePreview(
                        glassActive = isLiquidGlassEnabled,
                        agslSupported = agslSupported
                    )
                }

                item {
                    ExpressiveList(
                        content = listOf(
                            {
                                JumpRow(activeId = jumpPulse, entryId = "settings.experimental_liquid_glass") {
                                    ExpressiveListItem(
                                        onClick = { toggleLiquidGlass(!isLiquidGlassEnabled) },
                                        focusKey = "experimental.liquid_glass",
                                        leadingContent = {
                                            LeadingIcon(
                                                icon = Icons.Rounded.Layers,
                                                contentDescription = stringResource(R.string.exp_liquid_glass_title)
                                            )
                                        },
                                        headlineContent = {
                                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                                Text(
                                                    text = stringResource(R.string.exp_liquid_glass_title),
                                                    maxLines = 2,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                                FlowRow(
                                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                                    verticalArrangement = Arrangement.spacedBy(4.dp)
                                                ) {
                                                    ToolBadgePill(
                                                        text = stringResource(R.string.exp_badge),
                                                        color = scheme.tertiary
                                                    )
                                                    ToolBadgePill(
                                                        text = stringResource(
                                                            if (agslSupported) R.string.exp_liquid_glass_api_agsl
                                                            else R.string.exp_liquid_glass_api_fallback
                                                        ),
                                                        color = scheme.primary
                                                    )
                                                }
                                            }
                                        },
                                        supportingContent = {
                                            Text(
                                                text = stringResource(R.string.exp_liquid_glass_desc),
                                                modifier = Modifier.padding(top = 4.dp)
                                            )
                                        },
                                        trailingContent = {
                                            Switch(
                                                checked = isLiquidGlassEnabled,
                                                onCheckedChange = { toggleLiquidGlass(it) }
                                            )
                                        }
                                    )
                                }
                            }
                        )
                    )
                }
            }
        }
    }
}

private data class PreviewTab(
    val icon: ImageVector,
    val labelRes: Int
)

@Composable
private fun LiquidGlassInteractivePreview(
    glassActive: Boolean,
    agslSupported: Boolean
) {
    val context = LocalContext.current
    val scheme = MaterialTheme.colorScheme
    val reducedMotion = remember(context) { isReducedMotionEnabled(context) }
    val previewHaze = rememberHazeState()
    val stageShape = azShape(26.dp)

    var selectedTab by remember { mutableIntStateOf(0) }
    var tileDepthActive by remember { mutableStateOf(true) }
    var tileLensActive by remember { mutableStateOf(true) }
    var pressedNavCount by remember { mutableIntStateOf(0) }

    val previewTabs = remember {
        listOf(
            PreviewTab(Icons.Rounded.Home, R.string.exp_liquid_glass_preview_tab_home),
            PreviewTab(Icons.Rounded.Tune, R.string.exp_liquid_glass_preview_tab_tweaks),
            PreviewTab(Icons.Rounded.Settings, R.string.exp_liquid_glass_preview_tab_settings)
        )
    }

    val animatedTabIndex by animateFloatAsState(
        targetValue = selectedTab.toFloat(),
        animationSpec = if (reducedMotion) {
            snap()
        } else {
            spring(
                dampingRatio = Spring.DampingRatioMediumBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        },
        label = "expPreviewTabIndex"
    )
    val navBloom by animateFloatAsState(
        targetValue = if (glassActive && pressedNavCount > 0) 1f else 0f,
        animationSpec = if (reducedMotion) {
            snap()
        } else {
            spring(
                dampingRatio = Spring.DampingRatioMediumBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        },
        label = "expPreviewNavBloom"
    )

    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .then(
                if (glassActive) {
                    Modifier.liquidGlassCard(shape = stageShape, cornerRadiusDp = 26.dp, elevated = true)
                } else {
                    Modifier.clip(stageShape)
                }
            ),
        shape = stageShape,
        color = if (glassActive) Color.Transparent else scheme.surfaceContainerLow
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = stringResource(R.string.exp_liquid_glass_preview_title),
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold,
                    color = scheme.onSurface
                )
                ToolBadgePill(
                    text = stringResource(
                        if (glassActive) R.string.exp_liquid_glass_preview_status_active
                        else R.string.exp_liquid_glass_preview_status_off
                    ),
                    color = if (glassActive) scheme.primary else scheme.onSurfaceVariant
                )
            }

            // Live miniature stage: backdrop + interactive tiles + floating sliding lens dock
            val innerStageShape = azShape(22.dp)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(innerStageShape)
            ) {
                // Haze source layer behind the floating mini-nav
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .hazeSource(previewHaze)
                        .then(
                            if (glassActive) {
                                Modifier.liquidGlassAmbientBackdrop()
                            } else {
                                Modifier.background(scheme.surfaceContainerLowest)
                            }
                        )
                        .padding(start = 12.dp, end = 12.dp, top = 12.dp, bottom = 74.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        PreviewMiniTile(
                            modifier = Modifier.weight(1f),
                            icon = Icons.Rounded.BlurOn,
                            title = stringResource(R.string.exp_liquid_glass_preview_tile_blur),
                            subtitle = stringResource(
                                if (agslSupported) R.string.exp_liquid_glass_api_agsl
                                else R.string.exp_liquid_glass_api_fallback
                            ),
                            selected = tileDepthActive,
                            glassActive = glassActive,
                            focusKey = "experimental.preview.depth",
                            onClick = { tileDepthActive = !tileDepthActive }
                        )
                        PreviewMiniTile(
                            modifier = Modifier.weight(1f),
                            icon = Icons.Rounded.WaterDrop,
                            title = stringResource(R.string.exp_liquid_glass_preview_tile_motion),
                            subtitle = stringResource(previewTabs[selectedTab].labelRes),
                            selected = tileLensActive,
                            glassActive = glassActive,
                            focusKey = "experimental.preview.motion",
                            onClick = { tileLensActive = !tileLensActive }
                        )
                    }
                }

                // Floating miniature navigation bar demonstrating the elastic Liquid Glass lens
                val dockShape = RoundedCornerShape(percent = 50)
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(horizontal = 12.dp, vertical = 10.dp)
                        .fillMaxWidth()
                        .height(52.dp)
                        .then(
                            if (glassActive) {
                                Modifier.liquidGlassChrome(
                                    shape = dockShape,
                                    cornerRadiusDp = 26.dp,
                                    hazeState = previewHaze,
                                    blurRadius = 24.dp,
                                    pressProgress = navBloom * 0.45f
                                )
                            } else {
                                Modifier
                                    .clip(dockShape)
                                    .background(scheme.surfaceContainerHigh, dockShape)
                            }
                        )
                        .padding(4.dp)
                ) {
                    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
                        val density = LocalDensity.current
                        val slotWidthDp = maxWidth / previewTabs.size
                        val travelNorm = if (reducedMotion) {
                            0f
                        } else {
                            (abs(animatedTabIndex - animatedTabIndex.roundToInt()) * 2f).coerceIn(0f, 1f)
                        }
                        val extraStretchDp = if (glassActive) 10.dp * travelNorm else 0.dp
                        val lensWidthDp = (slotWidthDp + extraStretchDp).coerceAtMost(maxWidth)
                        val lensLeftPx = with(density) {
                            ((slotWidthDp * animatedTabIndex) - extraStretchDp * 0.5f)
                                .coerceIn(0.dp, (maxWidth - lensWidthDp).coerceAtLeast(0.dp))
                                .toPx()
                        }
                        val lensShape = RoundedCornerShape(percent = 50)
                        val bloomScaleX = if (glassActive && !reducedMotion) 1f + 0.04f * navBloom else 1f
                        val bloomScaleY = if (glassActive && !reducedMotion) {
                            (1f - 0.06f * travelNorm) * (1f + 0.05f * navBloom)
                        } else 1f

                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterStart)
                                .offset { IntOffset(x = lensLeftPx.roundToInt(), y = 0) }
                                .width(lensWidthDp)
                                .fillMaxHeight()
                                .graphicsLayer {
                                    scaleX = bloomScaleX
                                    scaleY = bloomScaleY
                                }
                                .then(
                                    if (glassActive) {
                                        Modifier.liquidGlassLens(
                                            shape = lensShape,
                                            cornerRadiusDp = 22.dp,
                                            stretch = travelNorm,
                                            bloom = navBloom
                                        )
                                    } else {
                                        Modifier
                                            .clip(lensShape)
                                            .background(scheme.primaryContainer, lensShape)
                                    }
                                )
                        )

                        Row(
                            modifier = Modifier.fillMaxSize(),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            previewTabs.forEachIndexed { idx, tab ->
                                val isSelected = idx == selectedTab
                                val tabInteraction = remember { MutableInteractionSource() }
                                val isPressed by tabInteraction.collectIsPressedAsState()
                                DisposableEffect(isPressed) {
                                    if (isPressed) {
                                        pressedNavCount++
                                        onDispose { pressedNavCount = (pressedNavCount - 1).coerceAtLeast(0) }
                                    } else {
                                        onDispose {}
                                    }
                                }
                                val tint by animateColorAsState(
                                    targetValue = when {
                                        glassActive && isSelected -> scheme.primary
                                        isSelected -> scheme.onPrimaryContainer
                                        else -> scheme.onSurfaceVariant
                                    },
                                    label = "expPreviewTabTint"
                                )
                                Row(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxHeight()
                                        .clip(lensShape)
                                        .gamepadFocusOutline(
                                            shape = lensShape,
                                            focusKey = "experimental.preview.tab.$idx",
                                            onActivate = { selectedTab = idx }
                                        )
                                        .clickable(
                                            interactionSource = tabInteraction,
                                            indication = null,
                                            onClick = { selectedTab = idx }
                                        ),
                                    horizontalArrangement = Arrangement.Center,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Icon(
                                        imageVector = tab.icon,
                                        contentDescription = stringResource(tab.labelRes),
                                        tint = tint,
                                        modifier = Modifier.size(18.dp)
                                    )
                                    Spacer(modifier = Modifier.width(5.dp))
                                    Text(
                                        text = stringResource(tab.labelRes),
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                                        color = tint,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        }
                    }
                }
            }

            Text(
                text = stringResource(R.string.exp_liquid_glass_preview_hint),
                style = MaterialTheme.typography.bodySmall,
                color = scheme.onSurfaceVariant
            )
        }
    }
}

@Composable
private fun PreviewMiniTile(
    modifier: Modifier,
    icon: ImageVector,
    title: String,
    subtitle: String,
    selected: Boolean,
    glassActive: Boolean,
    focusKey: String,
    onClick: () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val tileShape = azShape(18.dp)
    val interactionSource = remember { MutableInteractionSource() }
    val pressBloom by rememberLiquidPressBloom(
        interactionSource = interactionSource,
        enabled = glassActive
    )
    val iconContainerColor by animateColorAsState(
        targetValue = if (selected) scheme.primaryContainer else scheme.surfaceVariant.copy(alpha = 0.65f),
        label = "expMiniTileIconBg"
    )
    val iconTint by animateColorAsState(
        targetValue = if (selected) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
        label = "expMiniTileIconTint"
    )

    Surface(
        modifier = modifier
            .heightIn(min = 78.dp)
            .then(
                if (glassActive) {
                    Modifier
                        .liquidGlassPressScale(pressBloom, maxScale = 1.022f)
                        .liquidGlassCard(
                            shape = tileShape,
                            cornerRadiusDp = 18.dp,
                            pressProgress = pressBloom
                        )
                } else {
                    Modifier.clip(tileShape)
                }
            )
            .gamepadFocusOutline(
                shape = tileShape,
                focusKey = focusKey,
                onActivate = onClick
            )
            .clickable(
                interactionSource = interactionSource,
                indication = LocalIndication.current,
                onClick = onClick
            ),
        shape = tileShape,
        color = if (glassActive) Color.Transparent else scheme.surfaceContainer
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(azShape(10.dp))
                    .background(iconContainerColor),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = iconTint,
                    modifier = Modifier.size(18.dp)
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = scheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.labelSmall,
                    color = scheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}
