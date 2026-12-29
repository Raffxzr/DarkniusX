/*
 * Copyright (C) 2026-2027 Zexshia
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

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

package zr.darkniusx.ui.sidepanel

import zr.darkniusx.ui.gamespace.BentoSliderCard
import zr.darkniusx.ui.livemonitor.LiveMonitorWidget

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeDown
import androidx.compose.material.icons.automirrored.rounded.VolumeMute
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.BrightnessHigh
import androidx.compose.material.icons.rounded.BrightnessLow
import androidx.compose.material.icons.rounded.BrightnessMedium
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import zr.darkniusx.R
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import coil.compose.AsyncImage
import coil.request.ImageRequest
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.roundToInt
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.ui.component.ZenithSlider
import zr.darkniusx.ui.util.FreqInfoParser
import zr.darkniusx.ui.viewmodel.FreqPreviewRow


@Composable
fun CrosshairSubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    val ch = state.crosshair

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // 1. Active Reticle Preview & Master Switch Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SidePanelMorphBadge(
                        active = ch.enabled,
                        inactiveShape = SidePanelExpressiveShapes.Circle,
                        activeShape = SidePanelExpressiveShapes.Cookie9,
                        containerColor = if (ch.enabled) scheme.primaryContainer else scheme.surfaceContainerHighest,
                        size = 38.dp
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("my_location"),
                            contentDescription = null,
                            tint = if (ch.enabled) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(R.string.crosshair_active_preview),
                            style = MaterialTheme.typography.titleSmall,
                            color = scheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            text = stringResource(R.string.crosshair_updates_live),
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }

                M3ExpressiveSwitch(
                    checked = ch.enabled,
                    onCheckedChange = { state.toggleCrosshairQuick() }
                )
            }

            RogCrosshairPreviewStage(
                crosshair = ch,
                compact = true
            )
        }

        // 2. ROG Reticle Presets & Optional Custom Layers
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = stringResource(R.string.crosshair_presets_title),
                style = MaterialTheme.typography.titleSmall,
                color = scheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 2.dp)
            )
            RogCrosshairPresetGrid(
                crosshair = ch,
                enabled = true,
                compact = true,
                onSelectPreset = { state.selectCrosshairPreset(it) }
            )
            RogCrosshairCustomLayersSection(
                crosshair = ch,
                enabled = ch.enabled,
                compact = true,
                onToggleLayer = { state.toggleCrosshairLayer(it) }
            )
        }

        // 3. Gaming Color Swatches & High-Contrast Outline
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = stringResource(R.string.crosshair_reticle_color),
                style = MaterialTheme.typography.titleSmall,
                color = scheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 2.dp)
            )
            RogCrosshairColorAndOutlineSection(
                crosshair = ch,
                enabled = true,
                compact = true,
                onSelectColor = { state.setCrosshairColor(it) },
                onToggleOutline = { state.toggleCrosshairOutline() }
            )
        }

        // 4. Live Position Calibration D-Pad
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            RogCrosshairPositionPad(
                crosshair = ch,
                enabled = ch.enabled,
                compact = true,
                onNudge = { dx, dy -> state.nudgeCrosshairOffset(dx, dy) },
                onResetOffset = { state.resetCrosshairOffset() }
            )
        }

        // 5. Geometry & Opacity Controls
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            RogCrosshairGeometrySliders(
                crosshair = ch,
                enabled = ch.enabled,
                compact = true,
                onSizeChange = { state.updateCrosshairSize(it) },
                onThicknessChange = { state.updateCrosshairThickness(it) },
                onGapChange = { state.updateCrosshairGap(it) },
                onOpacityChange = { state.updateCrosshairOpacity(it) },
                onResetGeometry = { state.resetCrosshairGeometry() }
            )
        }
    }
}

@Composable
fun DisplaySubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    val filters = remember {
        listOf(
            "default" to R.string.default_label,
            "vivid" to R.string.color_preset_vivid,
            "warm" to R.string.color_preset_warm,
            "cool" to R.string.color_preset_cool,
            "amoled" to R.string.color_preset_amoled,
            "custom" to R.string.custom
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // 1. Visual Presets Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SidePanelMorphBadge(
                        active = state.isDisplayFilterModified,
                        inactiveShape = SidePanelExpressiveShapes.Circle,
                        activeShape = SidePanelExpressiveShapes.Cookie6,
                        containerColor = if (state.isDisplayFilterModified) scheme.primaryContainer else scheme.surfaceContainerHighest,
                        size = 38.dp
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("display_settings"),
                            contentDescription = null,
                            tint = if (state.isDisplayFilterModified) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(R.string.color_visual_presets),
                            style = MaterialTheme.typography.titleSmall,
                            color = scheme.onSurface
                        )
                        Text(
                            text = if (state.visualFilter == "custom") {
                                stringResource(R.string.color_custom_rgb_balance)
                            } else {
                                stringResource(R.string.color_tone_profile)
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                if (state.isDisplayFilterModified) {
                    Text(
                        text = stringResource(R.string.common_reset),
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = scheme.primary,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { state.selectVisualFilter("default") }
                            .padding(horizontal = 6.dp, vertical = 2.dp)
                    )
                }
            }

            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                filters.chunked(2).forEach { rowItems ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        rowItems.forEach { (id, labelRes) ->
                            val isActive = state.visualFilter == id
                            val presetDotColor = when (id) {
                                "vivid" -> Color(0xFFBA68C8)
                                "warm" -> Color(0xFFFFB74D)
                                "cool" -> Color(0xFF4FC3F7)
                                "amoled" -> Color(0xFF1A1A22)
                                "custom" -> scheme.primary
                                else -> scheme.onSurfaceVariant.copy(alpha = 0.65f)
                            }
                            M3ToggleTile(
                                active = isActive,
                                onClick = { state.selectVisualFilter(id) },
                                modifier = Modifier.weight(1f)
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                                        modifier = Modifier.weight(1f)
                                    ) {
                                        Surface(
                                            shape = CircleShape,
                                            color = presetDotColor,
                                            border = BorderStroke(
                                                width = 1.dp,
                                                color = if (id == "amoled") {
                                                    scheme.outlineVariant
                                                } else {
                                                    Color.White.copy(alpha = 0.3f)
                                                }
                                            ),
                                            modifier = Modifier.size(10.dp)
                                        ) {}
                                        Text(
                                            text = stringResource(labelRes),
                                            style = MaterialTheme.typography.labelLarge,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    AnimatedVisibility(
                                        visible = isActive,
                                        enter = fadeIn(tween(150)) + scaleIn(initialScale = 0.7f, animationSpec = tween(150)),
                                        exit = fadeOut(tween(110)) + scaleOut(targetScale = 0.7f, animationSpec = tween(110)),
                                        label = "DisplayPresetCheck"
                                    ) {
                                        Icon(
                                            imageVector = ZXSidePanelIcons.get("check"),
                                            contentDescription = null,
                                            modifier = Modifier.size(16.dp)
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. RGB Channel Balance Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = stringResource(R.string.color_rgb_balance),
                style = MaterialTheme.typography.titleSmall,
                color = scheme.onSurfaceVariant
            )

            SidePanelFilledSlider(
                label = stringResource(R.string.color_red_channel),
                valueText = "${state.rgbRed}%",
                value = state.rgbRed.toFloat(),
                min = 0f,
                max = 200f,
                step = 1f,
                variant = M3SliderVariant.Red,
                onValueChange = { state.updateRgbRedChannel(it.roundToInt()) }
            )
            SidePanelFilledSlider(
                label = stringResource(R.string.color_green_channel),
                valueText = "${state.rgbGreen}%",
                value = state.rgbGreen.toFloat(),
                min = 0f,
                max = 200f,
                step = 1f,
                variant = M3SliderVariant.Green,
                onValueChange = { state.updateRgbGreenChannel(it.roundToInt()) }
            )
            SidePanelFilledSlider(
                label = stringResource(R.string.color_blue_channel),
                valueText = "${state.rgbBlue}%",
                value = state.rgbBlue.toFloat(),
                min = 0f,
                max = 200f,
                step = 1f,
                variant = M3SliderVariant.Blue,
                onValueChange = { state.updateRgbBlueChannel(it.roundToInt()) }
            )
        }

        // 3. Saturation Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = stringResource(R.string.color_display_tuning),
                style = MaterialTheme.typography.titleSmall,
                color = scheme.onSurfaceVariant
            )

            SidePanelFilledSlider(
                label = stringResource(R.string.color_saturation),
                valueText = "${state.saturation}%",
                value = state.saturation.toFloat(),
                min = 0f,
                max = 200f,
                step = 1f,
                variant = M3SliderVariant.Primary,
                onValueChange = { state.updateDisplaySaturation(it.roundToInt()) }
            )
        }
    }
}

@Composable
fun AppsManagerSubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    var showSystemApps by remember { mutableStateOf(false) }

    val userApps = remember(state.installedApps) { state.installedApps.filter { !it.isSystemApp } }
    val displayedApps = if (showSystemApps) state.installedApps else userApps

    Box(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            M3WidgetCard(
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                // Header row with title, description, and singular System Apps toggle
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (state.appsPickMode) {
                                stringResource(R.string.sidepanel_apps_edit_shortcuts)
                            } else {
                                stringResource(R.string.sidepanel_apps_more)
                            },
                            style = MaterialTheme.typography.titleSmall,
                            color = scheme.onSurface,
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            text = if (state.appsPickMode) {
                                stringResource(R.string.sidepanel_apps_pick_desc)
                            } else {
                                stringResource(R.string.sidepanel_apps_launch_desc)
                            },
                            style = MaterialTheme.typography.labelSmall,
                            color = scheme.onSurfaceVariant
                        )
                    }

                    // Singular System Apps toggle (Material 3 container pill)
                    val toggleContainer by animateColorAsState(
                        targetValue = if (showSystemApps) scheme.primaryContainer else scheme.surfaceContainerHighest,
                        animationSpec = tween(180),
                        label = "systemToggleContainer"
                    )
                    val toggleContent by animateColorAsState(
                        targetValue = if (showSystemApps) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
                        animationSpec = tween(180),
                        label = "systemToggleContent"
                    )
                    val systemAppsWarning = stringResource(R.string.sidepanel_apps_system_warning)
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = toggleContainer,
                        contentColor = toggleContent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .clickable {
                                val next = !showSystemApps
                                showSystemApps = next
                                if (next) {
                                    state.showToast(systemAppsWarning, "warning")
                                }
                            }
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Icon(
                                imageVector = ZXSidePanelIcons.get(if (showSystemApps) "check" else "tune"),
                                contentDescription = null,
                                tint = toggleContent,
                                modifier = Modifier.size(14.dp)
                            )
                            Text(
                                text = stringResource(R.string.sidepanel_apps_system),
                                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                                color = toggleContent
                            )
                        }
                    }
                }

                if (state.installedApps.isEmpty()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 24.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = stringResource(R.string.sidepanel_apps_loading),
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onSurfaceVariant
                        )
                    }
                } else if (displayedApps.isEmpty()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 24.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = if (!showSystemApps) {
                                stringResource(R.string.sidepanel_apps_no_user_apps)
                            } else {
                                stringResource(R.string.sidepanel_apps_no_apps)
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onSurfaceVariant
                        )
                    }
                } else {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        displayedApps.chunked(3).forEach { rowApps ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                rowApps.forEach { app ->
                                    val isAdded = state.quickApps.contains(app.packageName)
                                    val isActiveGame = app.packageName == state.activeGamePackage
                                    val containerColor by animateColorAsState(
                                        targetValue = when {
                                            isActiveGame -> scheme.surfaceContainerHighest.copy(alpha = 0.5f)
                                            state.appsPickMode && isAdded -> scheme.primaryContainer
                                            else -> scheme.surfaceContainerHighest
                                        },
                                        animationSpec = tween(durationMillis = 200),
                                        label = "AppCellContainer"
                                    )
                                    val contentColor by animateColorAsState(
                                        targetValue = when {
                                            isActiveGame -> scheme.onSurfaceVariant.copy(alpha = 0.6f)
                                            state.appsPickMode && isAdded -> scheme.onPrimaryContainer
                                            else -> scheme.onSurface
                                        },
                                        animationSpec = tween(durationMillis = 200),
                                        label = "AppCellContent"
                                    )
                                    val shape = RoundedCornerShape(18.dp)

                                    Surface(
                                        shape = shape,
                                        color = containerColor,
                                        contentColor = contentColor,
                                        modifier = Modifier
                                            .weight(1f)
                                            .height(96.dp)
                                            .clip(shape)
                                            .clickable {
                                                if (isActiveGame) {
                                                    state.showToastRes(
                                                        R.string.sidepanel_toast_cannot_float_current_game,
                                                        "Cannot open current game in floating window",
                                                        "block"
                                                    )
                                                } else if (state.appsPickMode) {
                                                    state.toggleQuickApp(app.packageName)
                                                } else {
                                                    state.launchQuickApp(app.packageName)
                                                }
                                            }
                                    ) {
                                        Box(
                                            modifier = Modifier.fillMaxSize(),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Column(
                                                modifier = Modifier
                                                    .fillMaxSize()
                                                    .padding(horizontal = 6.dp, vertical = 8.dp),
                                                horizontalAlignment = Alignment.CenterHorizontally,
                                                verticalArrangement = Arrangement.Center
                                            ) {
                                                if (app.iconBitmap != null) {
                                                    Image(
                                                        bitmap = app.iconBitmap,
                                                        contentDescription = app.name,
                                                        contentScale = ContentScale.Fit,
                                                        modifier = Modifier
                                                            .size(36.dp)
                                                            .graphicsLayer { if (isActiveGame) alpha = 0.45f }
                                                            .clip(RoundedCornerShape(10.dp))
                                                    )
                                                } else {
                                                    Icon(
                                                        imageVector = ZXSidePanelIcons.get("grid_view"),
                                                        contentDescription = app.name,
                                                        tint = contentColor,
                                                        modifier = Modifier.size(30.dp)
                                                    )
                                                }
                                                Spacer(Modifier.height(4.dp))
                                                Box(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .height(28.dp),
                                                    contentAlignment = Alignment.TopCenter
                                                ) {
                                                    Text(
                                                        text = if (isActiveGame) "${app.name}\n(Active Game)" else app.name,
                                                        style = MaterialTheme.typography.labelSmall,
                                                        color = contentColor,
                                                        textAlign = TextAlign.Center,
                                                        maxLines = 2,
                                                        overflow = TextOverflow.Ellipsis
                                                    )
                                                }
                                            }

                                            // Top-Right Badge: Only shown in edit mode
                                            if (state.appsPickMode && !isActiveGame) {
                                                Box(
                                                    modifier = Modifier
                                                        .align(Alignment.TopEnd)
                                                        .padding(top = 6.dp, end = 6.dp)
                                                        .size(20.dp)
                                                        .clip(CircleShape)
                                                        .background(
                                                            if (isAdded) scheme.primary
                                                            else scheme.surfaceContainerHighest
                                                        ),
                                                    contentAlignment = Alignment.Center
                                                ) {
                                                    Icon(
                                                        imageVector = ZXSidePanelIcons.get(if (isAdded) "check" else "add"),
                                                        contentDescription = null,
                                                        tint = if (isAdded) scheme.onPrimary else scheme.onSurface,
                                                        modifier = Modifier.size(13.dp)
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                                repeat(3 - rowApps.size) {
                                    Spacer(modifier = Modifier.weight(1f).height(96.dp))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun FreqLimitSubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    val anyLimited = state.cpuFreqOffsetIndex > 0 || state.gpuFreqOffsetIndex > 0

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // Live Thermal & Active Profile Context Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SidePanelMorphBadge(
                        active = anyLimited,
                        inactiveShape = SidePanelExpressiveShapes.Circle,
                        activeShape = SidePanelExpressiveShapes.Cookie9,
                        containerColor = if (anyLimited) scheme.primaryContainer else scheme.surfaceContainerHighest,
                        size = 38.dp
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("speed"),
                            contentDescription = null,
                            tint = if (anyLimited) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = state.currentProfileDisplayName,
                            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = scheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            text = stringResource(R.string.sidepanel_freq_limit_all_profiles_note),
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onSurfaceVariant,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }

                Surface(
                    shape = CircleShape,
                    color = scheme.surfaceContainerHighest,
                    contentColor = scheme.onSurface
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("thermostat"),
                            contentDescription = null,
                            tint = scheme.primary,
                            modifier = Modifier.size(13.dp)
                        )
                        Text(
                            text = "${state.tempCelsius}°C",
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontWeight = FontWeight.Bold,
                                fontFeatureSettings = "tnum"
                            ),
                            color = scheme.onSurface
                        )
                    }
                }
            }
        }

        if (state.isFreqInfoLoading && state.cpuClustersFreqInfo.isEmpty() && state.gpuFreqTableInfo == null) {
            M3WidgetCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp,
                        color = scheme.primary
                    )
                    Text(
                        text = stringResource(R.string.sidepanel_freq_limit_loading),
                        style = MaterialTheme.typography.bodySmall,
                        color = scheme.onSurfaceVariant
                    )
                }
            }
        } else if (state.freqInfoError != null && state.cpuClustersFreqInfo.isEmpty() && state.gpuFreqTableInfo == null) {
            M3WidgetCard(
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        imageVector = ZXSidePanelIcons.get("warning"),
                        contentDescription = null,
                        tint = scheme.error,
                        modifier = Modifier.size(18.dp)
                    )
                    Text(
                        text = state.freqInfoError ?: stringResource(R.string.sidepanel_freq_limit_error),
                        style = MaterialTheme.typography.bodySmall,
                        color = scheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f)
                    )
                }
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = scheme.primaryContainer,
                    contentColor = scheme.onPrimaryContainer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable { state.refreshFreqInfo(force = true) }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(
                            text = stringResource(R.string.sidepanel_freq_limit_retry),
                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold)
                        )
                    }
                }
            }
        }

        if (!state.isRootAvailable) {
            M3WidgetCard {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        imageVector = ZXSidePanelIcons.get("warning"),
                        contentDescription = null,
                        tint = scheme.error,
                        modifier = Modifier.size(18.dp)
                    )
                    Text(
                        text = stringResource(R.string.str_root_access_denied),
                        style = MaterialTheme.typography.bodySmall,
                        color = scheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }

        SidePanelFreqLimitCard(
            icon = "speed",
            title = stringResource(R.string.freq_offset),
            selectedIndex = state.cpuFreqOffsetIndex,
            enabled = state.isRootAvailable,
            previewProvider = { idx -> FreqInfoParser.buildCpuFreqPreviews(state.cpuClustersFreqInfo, idx) },
            onCommit = { idx -> state.updateCpuFreqOffset(idx) }
        )

        SidePanelFreqLimitCard(
            icon = "memory",
            title = stringResource(R.string.gpu_freq_offset),
            selectedIndex = state.gpuFreqOffsetIndex,
            enabled = state.isRootAvailable,
            previewProvider = { idx -> FreqInfoParser.buildGpuFreqPreviews(state.gpuFreqTableInfo, idx) },
            onCommit = { idx -> state.updateGpuFreqOffset(idx) }
        )
    }
}

@Composable
private fun SidePanelFreqLimitCard(
    icon: String,
    title: String,
    selectedIndex: Int,
    enabled: Boolean = true,
    previewProvider: (Int) -> List<FreqPreviewRow>,
    onCommit: (Int) -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val labels = FreqInfoParser.OFFSET_LABELS
    val maxIndex = (labels.size - 1).coerceAtLeast(1)
    var sliderValue by remember {
        mutableFloatStateOf(selectedIndex.coerceIn(0, maxIndex).toFloat())
    }
    LaunchedEffect(selectedIndex) {
        sliderValue = selectedIndex.coerceIn(0, maxIndex).toFloat()
    }
    val currentIndex = sliderValue.roundToInt().coerceIn(0, maxIndex)
    val isLimited = currentIndex > 0
    val previews = previewProvider(currentIndex)

    M3WidgetCard(
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.weight(1f)
            ) {
                Icon(
                    imageVector = ZXSidePanelIcons.get(icon),
                    contentDescription = null,
                    tint = if (isLimited) scheme.primary else scheme.onSurfaceVariant,
                    modifier = Modifier.size(18.dp)
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = scheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            Surface(
                shape = RoundedCornerShape(10.dp),
                color = if (isLimited) scheme.primaryContainer else scheme.surfaceContainerHighest,
                contentColor = if (isLimited) scheme.onPrimaryContainer else scheme.onSurfaceVariant
            ) {
                Text(
                    text = if (isLimited) labels[currentIndex] else stringResource(R.string.freq_limit_off_short),
                    style = MaterialTheme.typography.labelMedium.copy(
                        fontWeight = FontWeight.Bold,
                        fontFeatureSettings = "tnum"
                    ),
                    modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp)
                )
            }
        }

        ZenithSlider(
            value = sliderValue,
            onValueChange = { if (enabled) sliderValue = it },
            onValueChangeFinished = {
                if (enabled) {
                    val snapped = sliderValue.roundToInt().coerceIn(0, maxIndex)
                    sliderValue = snapped.toFloat()
                    onCommit(snapped)
                }
            },
            valueRange = 0f..maxIndex.toFloat(),
            steps = (maxIndex - 1).coerceAtLeast(0),
            enabled = enabled,
            modifier = Modifier
                .fillMaxWidth()
                .height(36.dp)
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            labels.forEachIndexed { idx, label ->
                val tick = if (idx == 0) stringResource(R.string.freq_limit_off_short) else label.removeSuffix("%")
                val active = idx == currentIndex
                Text(
                    text = tick,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
                        fontFeatureSettings = "tnum"
                    ),
                    color = if (active) scheme.primary else scheme.onSurfaceVariant
                )
            }
        }

        Surface(
            shape = RoundedCornerShape(12.dp),
            color = scheme.surfaceContainerHighest,
            modifier = Modifier.fillMaxWidth()
        ) {
            if (previews.isEmpty()) {
                Text(
                    text = stringResource(R.string.freq_limit_preview_unavailable),
                    style = MaterialTheme.typography.labelSmall,
                    color = scheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                )
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    previews.forEach { row ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = row.label,
                                style = MaterialTheme.typography.labelSmall,
                                color = scheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            if (row.isLimited) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    Text(
                                        text = stringResource(R.string.freq_limit_mhz_only, row.targetMhz),
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontWeight = FontWeight.Bold,
                                            fontFeatureSettings = "tnum"
                                        ),
                                        color = scheme.primary
                                    )
                                    Text(
                                        text = stringResource(R.string.freq_limit_of_max_mhz, row.maxMhz),
                                        style = MaterialTheme.typography.labelSmall.copy(
                                            fontFeatureSettings = "tnum"
                                        ),
                                        color = scheme.onSurfaceVariant
                                    )
                                }
                            } else {
                                Text(
                                    text = stringResource(R.string.freq_limit_max_mhz, row.maxMhz),
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontWeight = FontWeight.Medium,
                                        fontFeatureSettings = "tnum"
                                    ),
                                    color = scheme.onSurface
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
fun RamFlushSubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    var pendingExtremeConfirm by remember { mutableStateOf(false) }

    val targetUsedFraction = if (state.ramTotalMb > 0L) {
        (state.ramUsedMb.toFloat() / state.ramTotalMb.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }
    val animatedUsedFraction by animateFloatAsState(
        targetValue = targetUsedFraction,
        animationSpec = tween(320),
        label = "RamUsageFraction"
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // 1. Live Memory Telemetry & Last Flush Summary Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SidePanelMorphBadge(
                        active = state.isRamFlushing,
                        inactiveShape = SidePanelExpressiveShapes.Circle,
                        activeShape = SidePanelExpressiveShapes.Cookie9,
                        containerColor = if (state.isRamFlushing) scheme.primaryContainer else scheme.surfaceContainerHighest,
                        size = 38.dp
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("cleaning_services"),
                            contentDescription = null,
                            tint = if (state.isRamFlushing) scheme.onPrimaryContainer else scheme.primary,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(R.string.sidepanel_ram_flush_title),
                            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = scheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        if (state.ramWhitelistCount > 0) {
                            Text(
                                text = stringResource(
                                    R.string.sidepanel_ram_flush_whitelist_count,
                                    state.ramWhitelistCount
                                ),
                                style = MaterialTheme.typography.bodySmall,
                                color = scheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }

                Surface(
                    shape = CircleShape,
                    color = scheme.surfaceContainerHighest,
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .clickable(enabled = !state.isRamStatusLoading && !state.isRamFlushing) {
                            state.refreshRamStatus()
                        }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        if (state.isRamStatusLoading) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(16.dp),
                                strokeWidth = 2.dp,
                                color = scheme.primary
                            )
                        } else {
                            Icon(
                                imageVector = ZXSidePanelIcons.get("refresh"),
                                contentDescription = stringResource(R.string.sidepanel_freq_limit_retry),
                                tint = scheme.onSurface,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                }
            }

            if (state.ramTotalMb > 0L) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = stringResource(
                                R.string.sidepanel_ram_flush_used,
                                state.ramUsedMb,
                                state.ramTotalMb
                            ),
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontWeight = FontWeight.Medium,
                                fontFeatureSettings = "tnum"
                            ),
                            color = scheme.onSurfaceVariant
                        )
                        Text(
                            text = stringResource(
                                R.string.sidepanel_ram_flush_available,
                                state.ramAvailableMb
                            ),
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontWeight = FontWeight.Bold,
                                fontFeatureSettings = "tnum"
                            ),
                            color = scheme.primary
                        )
                    }
                    LinearProgressIndicator(
                        progress = { animatedUsedFraction },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(CircleShape),
                        color = if (animatedUsedFraction >= 0.85f) scheme.error else scheme.primary,
                        trackColor = scheme.surfaceContainerHighest
                    )
                }
            } else if (state.isRamStatusLoading) {
                Text(
                    text = stringResource(R.string.sidepanel_ram_flush_loading),
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.onSurfaceVariant
                )
            }

            state.lastFlushResult?.let { last ->
                val lastModeLabel = when (last.mode) {
                    "aggressive" -> stringResource(R.string.flush_mode_aggressive)
                    "extreme" -> stringResource(R.string.flush_mode_extreme)
                    else -> stringResource(R.string.flush_mode_safe)
                }
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = scheme.surfaceContainerHighest,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        text = stringResource(
                            R.string.sidepanel_ram_flush_last_summary,
                            lastModeLabel,
                            last.reclaimedMb,
                            last.killedProcesses
                        ),
                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                        color = scheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp)
                    )
                }
            }

            if (state.ramStatusError != null) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        imageVector = ZXSidePanelIcons.get("warning"),
                        contentDescription = null,
                        tint = scheme.error,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = state.ramStatusError ?: stringResource(R.string.sidepanel_ram_flush_error),
                        style = MaterialTheme.typography.bodySmall,
                        color = scheme.error,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
        }

        // 2. Flush Mode Action Cards (Safe, Aggressive, Extreme)
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            SidePanelFlushModeRow(
                icon = "shield",
                title = stringResource(R.string.flush_mode_safe),
                description = stringResource(R.string.flush_mode_safe_desc),
                containerColor = scheme.secondaryContainer,
                contentColor = scheme.onSecondaryContainer,
                running = state.isRamFlushing && state.ramFlushModeRunning == "safe",
                enabled = !state.isRamFlushing,
                onClick = {
                    pendingExtremeConfirm = false
                    state.triggerRamFlush("safe")
                }
            )

            SidePanelFlushModeRow(
                icon = "cleaning_services",
                title = stringResource(R.string.flush_mode_aggressive),
                description = stringResource(R.string.flush_mode_aggressive_desc),
                containerColor = scheme.tertiaryContainer,
                contentColor = scheme.onTertiaryContainer,
                running = state.isRamFlushing && state.ramFlushModeRunning == "aggressive",
                enabled = !state.isRamFlushing,
                onClick = {
                    pendingExtremeConfirm = false
                    state.triggerRamFlush("aggressive")
                }
            )

            SidePanelFlushModeRow(
                icon = "warning",
                title = stringResource(R.string.flush_mode_extreme),
                description = stringResource(R.string.flush_mode_extreme_desc),
                containerColor = if (pendingExtremeConfirm) scheme.error else scheme.errorContainer,
                contentColor = if (pendingExtremeConfirm) scheme.onError else scheme.onErrorContainer,
                running = state.isRamFlushing && state.ramFlushModeRunning == "extreme",
                enabled = !state.isRamFlushing,
                onClick = {
                    pendingExtremeConfirm = !pendingExtremeConfirm
                }
            )

            AnimatedVisibility(
                visible = pendingExtremeConfirm && !state.isRamFlushing,
                enter = expandVertically() + fadeIn(tween(150)),
                exit = shrinkVertically() + fadeOut(tween(120))
            ) {
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = scheme.errorContainer,
                    contentColor = scheme.onErrorContainer,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.sidepanel_ram_flush_extreme_confirm),
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.onErrorContainer
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Surface(
                                shape = RoundedCornerShape(12.dp),
                                color = scheme.surfaceContainerHigh,
                                contentColor = scheme.onSurface,
                                modifier = Modifier
                                    .weight(1f)
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable { pendingExtremeConfirm = false }
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Text(
                                        text = stringResource(R.string.common_cancel),
                                        style = MaterialTheme.typography.labelMedium
                                    )
                                }
                            }
                            Surface(
                                shape = RoundedCornerShape(12.dp),
                                color = scheme.error,
                                contentColor = scheme.onError,
                                modifier = Modifier
                                    .weight(1f)
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable {
                                        pendingExtremeConfirm = false
                                        state.triggerRamFlush("extreme")
                                    }
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Text(
                                        text = stringResource(R.string.sidepanel_ram_flush_confirm_btn),
                                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold)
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

@Composable
private fun SidePanelFlushModeRow(
    icon: String,
    title: String,
    description: String,
    containerColor: Color,
    contentColor: Color,
    running: Boolean,
    enabled: Boolean,
    onClick: () -> Unit
) {
    val shape = RoundedCornerShape(16.dp)
    Surface(
        shape = shape,
        color = containerColor,
        contentColor = contentColor,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .graphicsLayer { alpha = if (enabled || running) 1f else 0.55f }
            .clip(shape)
            .clickable(enabled = enabled, onClick = onClick)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Box(
                modifier = Modifier.size(22.dp),
                contentAlignment = Alignment.Center
            ) {
                if (running) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(18.dp),
                        strokeWidth = 2.dp,
                        color = contentColor
                    )
                } else {
                    Icon(
                        imageVector = ZXSidePanelIcons.get(icon),
                        contentDescription = null,
                        tint = contentColor,
                        modifier = Modifier.size(19.dp)
                    )
                }
            }
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                Text(
                    text = if (running) stringResource(R.string.sidepanel_ram_flush_running_short) else title,
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = contentColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = description,
                    style = MaterialTheme.typography.bodySmall,
                    color = contentColor.copy(alpha = 0.82f),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
fun ThermalKillerSubscreen(
    state: ZXSidePanelStateHolder
) {
    val scheme = MaterialTheme.colorScheme
    val context = LocalContext.current
    val status = state.thermalStatus
    var pendingStaticConfirm by remember { mutableStateOf(false) }

    val currentMode = status?.config?.mode ?: "off"
    val engaged = status?.runtime?.engaged == true
    val safetyTripped = status?.runtime?.safetyTripped == true

    val statusLabel = when {
        safetyTripped -> stringResource(R.string.sidepanel_thermal_status_tripped)
        engaged -> stringResource(R.string.sidepanel_thermal_status_engaged)
        currentMode != "off" -> stringResource(R.string.sidepanel_thermal_status_standby)
        else -> stringResource(R.string.sidepanel_thermal_status_off)
    }
    val statusBg = when {
        safetyTripped -> scheme.errorContainer
        engaged -> scheme.primaryContainer
        currentMode != "off" -> scheme.secondaryContainer
        else -> scheme.surfaceContainerHighest
    }
    val statusFg = when {
        safetyTripped -> scheme.onErrorContainer
        engaged -> scheme.onPrimaryContainer
        currentMode != "off" -> scheme.onSecondaryContainer
        else -> scheme.onSurfaceVariant
    }

    val batteryTempText = status?.runtime?.batteryTempC?.let {
        String.format(Locale.US, "%.1f°C", it)
    } ?: "${state.tempCelsius}°C"
    val socTempText = status?.runtime?.socTempC?.let {
        String.format(Locale.US, "%.1f°C", it)
    } ?: stringResource(R.string.sidepanel_thermal_temp_na)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        // 1. Live Thermal & Safety Status Hero Card
        M3WidgetCard(
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SidePanelMorphBadge(
                        active = engaged || safetyTripped,
                        inactiveShape = SidePanelExpressiveShapes.Circle,
                        activeShape = SidePanelExpressiveShapes.Cookie9,
                        containerColor = statusBg,
                        size = 38.dp
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get(if (safetyTripped) "warning" else "local_fire_department"),
                            contentDescription = null,
                            tint = statusFg,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(R.string.sidepanel_thermal_title),
                            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = scheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Surface(
                            shape = CircleShape,
                            color = statusBg,
                            contentColor = statusFg
                        ) {
                            Text(
                                text = statusLabel,
                                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
                                maxLines = 1
                            )
                        }
                    }
                }

                Surface(
                    shape = CircleShape,
                    color = scheme.surfaceContainerHighest,
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .clickable(enabled = !state.isThermalLoading && !state.isThermalMutating) {
                            state.refreshThermalStatus()
                        }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        if (state.isThermalLoading || state.isThermalMutating) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(16.dp),
                                strokeWidth = 2.dp,
                                color = scheme.primary
                            )
                        } else {
                            Icon(
                                imageVector = ZXSidePanelIcons.get("refresh"),
                                contentDescription = stringResource(R.string.sidepanel_freq_limit_retry),
                                tint = scheme.onSurface,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = scheme.surfaceContainerHighest,
                    modifier = Modifier.weight(1f)
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.sidepanel_thermal_battery_label),
                            style = MaterialTheme.typography.labelSmall,
                            color = scheme.onSurfaceVariant
                        )
                        Text(
                            text = batteryTempText,
                            style = MaterialTheme.typography.titleSmall.copy(
                                fontWeight = FontWeight.Bold,
                                fontFeatureSettings = "tnum"
                            ),
                            color = if (safetyTripped) scheme.error else scheme.onSurface
                        )
                    }
                }
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = scheme.surfaceContainerHighest,
                    modifier = Modifier.weight(1f)
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.sidepanel_thermal_soc_label),
                            style = MaterialTheme.typography.labelSmall,
                            color = scheme.onSurfaceVariant
                        )
                        Text(
                            text = socTempText,
                            style = MaterialTheme.typography.titleSmall.copy(
                                fontWeight = FontWeight.Bold,
                                fontFeatureSettings = "tnum"
                            ),
                            color = scheme.onSurface
                        )
                    }
                }
            }

            if (status != null) {
                val safetyText = if (status.config.safetyEnabled) {
                    stringResource(R.string.sidepanel_thermal_safety_cutoff, status.config.safetyTempC)
                } else {
                    stringResource(R.string.sidepanel_thermal_safety_disabled)
                }
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = if (safetyTripped || !status.config.safetyEnabled) {
                        scheme.errorContainer
                    } else {
                        scheme.surfaceContainerHighest
                    },
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get(if (safetyTripped) "warning" else "shield"),
                            contentDescription = null,
                            tint = if (safetyTripped || !status.config.safetyEnabled) {
                                scheme.onErrorContainer
                            } else {
                                scheme.primary
                            },
                            modifier = Modifier.size(14.dp)
                        )
                        Text(
                            text = safetyText,
                            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                            color = if (safetyTripped || !status.config.safetyEnabled) {
                                scheme.onErrorContainer
                            } else {
                                scheme.onSurfaceVariant
                            }
                        )
                    }
                }
            } else if (state.isThermalLoading) {
                Text(
                    text = stringResource(R.string.sidepanel_thermal_loading),
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.onSurfaceVariant
                )
            }

            if (state.thermalError != null) {
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("warning"),
                            contentDescription = null,
                            tint = scheme.error,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = state.thermalError ?: stringResource(R.string.sidepanel_thermal_error),
                            style = MaterialTheme.typography.bodySmall,
                            color = scheme.error,
                            modifier = Modifier.weight(1f)
                        )
                    }
                    if (status == null) {
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = scheme.primaryContainer,
                            contentColor = scheme.onPrimaryContainer,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { state.refreshThermalStatus() }
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = stringResource(R.string.sidepanel_freq_limit_retry),
                                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold)
                                )
                            }
                        }
                    }
                }
            }
        }

        // 2. Quick Mode Selector (Off / Auto / Static)
        if (status != null) {
            M3WidgetCard(
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                val modes = listOf(
                    "off" to stringResource(R.string.sidepanel_thermal_mode_off),
                    "auto" to stringResource(R.string.sidepanel_thermal_mode_auto),
                    "static" to stringResource(R.string.sidepanel_thermal_mode_static)
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    modes.forEach { (modeId, label) ->
                        val isSelected = currentMode == modeId
                        val isStaticPending = modeId == "static" && pendingStaticConfirm
                        val bgColor by animateColorAsState(
                            targetValue = when {
                                isStaticPending -> scheme.error
                                isSelected && modeId == "static" -> scheme.errorContainer
                                isSelected -> scheme.primaryContainer
                                else -> scheme.surfaceContainerHighest
                            },
                            animationSpec = tween(200),
                            label = "ThermalModeBg_$modeId"
                        )
                        val fgColor by animateColorAsState(
                            targetValue = when {
                                isStaticPending -> scheme.onError
                                isSelected && modeId == "static" -> scheme.onErrorContainer
                                isSelected -> scheme.onPrimaryContainer
                                else -> scheme.onSurface
                            },
                            animationSpec = tween(200),
                            label = "ThermalModeFg_$modeId"
                        )
                        val pillShape = RoundedCornerShape(14.dp)
                        Surface(
                            shape = pillShape,
                            color = bgColor,
                            contentColor = fgColor,
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 44.dp)
                                .clip(pillShape)
                                .clickable(enabled = !state.isThermalMutating) {
                                    if (modeId == "static" && currentMode != "static") {
                                        pendingStaticConfirm = !pendingStaticConfirm
                                    } else {
                                        pendingStaticConfirm = false
                                        if (modeId != currentMode) {
                                            state.setThermalMode(modeId)
                                        }
                                    }
                                }
                        ) {
                            Box(
                                modifier = Modifier.fillMaxWidth(),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = label,
                                    style = MaterialTheme.typography.labelMedium.copy(
                                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium
                                    ),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }

                AnimatedVisibility(
                    visible = pendingStaticConfirm && !state.isThermalMutating,
                    enter = expandVertically() + fadeIn(tween(150)),
                    exit = shrinkVertically() + fadeOut(tween(120))
                ) {
                    Surface(
                        shape = RoundedCornerShape(14.dp),
                        color = scheme.errorContainer,
                        contentColor = scheme.onErrorContainer,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                text = stringResource(R.string.sidepanel_thermal_static_confirm),
                                style = MaterialTheme.typography.bodySmall,
                                color = scheme.onErrorContainer
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Surface(
                                    shape = RoundedCornerShape(12.dp),
                                    color = scheme.surfaceContainerHigh,
                                    contentColor = scheme.onSurface,
                                    modifier = Modifier
                                        .weight(1f)
                                        .heightIn(min = 44.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .clickable { pendingStaticConfirm = false }
                                ) {
                                    Box(contentAlignment = Alignment.Center) {
                                        Text(
                                            text = stringResource(R.string.common_cancel),
                                            style = MaterialTheme.typography.labelMedium
                                        )
                                    }
                                }
                                Surface(
                                    shape = RoundedCornerShape(12.dp),
                                    color = scheme.error,
                                    contentColor = scheme.onError,
                                    modifier = Modifier
                                        .weight(1f)
                                        .heightIn(min = 44.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .clickable {
                                            pendingStaticConfirm = false
                                            state.setThermalMode("static")
                                        }
                                ) {
                                    Box(contentAlignment = Alignment.Center) {
                                        Text(
                                            text = stringResource(R.string.sidepanel_thermal_static_confirm_btn),
                                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold)
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Active Game Auto-Mode Toggle
            val activePkg = state.activeGamePackage?.trim().orEmpty()
            if (currentMode == "auto" &&
                DarkniusToolsRepository.isValidDottedPackage(activePkg) &&
                !DarkniusToolsRepository.isSpoofProtectedPackage(activePkg)
            ) {
                val activeLabel = remember(activePkg) {
                    ZXSidePanelConfigStore.resolveAppLabel(context, activePkg)
                }
                val isIncluded = status.config.packages.contains(activePkg)
                M3WidgetCard {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp)
                        ) {
                            Text(
                                text = activeLabel,
                                style = MaterialTheme.typography.titleSmall,
                                color = scheme.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = stringResource(R.string.sidepanel_thermal_active_game_desc),
                                style = MaterialTheme.typography.bodySmall,
                                color = scheme.onSurfaceVariant,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        M3ExpressiveSwitch(
                            checked = isIncluded,
                            onCheckedChange = {
                                if (!state.isThermalMutating) {
                                    state.toggleThermalActiveGame()
                                }
                            }
                        )
                    }
                }
            }

            // 4. Emergency Restore Action
            if (engaged || safetyTripped) {
                Surface(
                    shape = RoundedCornerShape(16.dp),
                    color = scheme.errorContainer,
                    contentColor = scheme.onErrorContainer,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .clickable(enabled = !state.isThermalMutating) {
                            pendingStaticConfirm = false
                            state.restoreThermal()
                        }
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = ZXSidePanelIcons.get("restart_alt"),
                            contentDescription = null,
                            tint = scheme.onErrorContainer,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = stringResource(R.string.sidepanel_thermal_restore_now),
                            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                            color = scheme.onErrorContainer
                        )
                    }
                }
            }
        }
    }
}
