/*
 * Copyright (C) 2026 Raffxzr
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

package zr.darkniusx.ui.sidepanel

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CropSquare
import androidx.compose.material.icons.rounded.FiberManualRecord
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowLeft
import androidx.compose.material.icons.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import zr.darkniusx.R
import zr.darkniusx.ui.component.ZenithSlider
import zr.darkniusx.ui.component.gamepadFocusOutline
import zr.darkniusx.ui.theme.azShape

/**
 * Shared ROG Game Genie-inspired Crosshair preview stage rendered in DarkniusX's
 * native Material 3 / Liquid Glass visual language.
 */
@Composable
fun RogCrosshairPreviewStage(
    crosshair: SidePanelCrosshairState,
    compact: Boolean = false,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    val statusBg by animateColorAsState(
        targetValue = if (crosshair.enabled) scheme.primaryContainer else scheme.surfaceContainerHigh,
        animationSpec = tween(220),
        label = "RogChStatusBg"
    )
    val statusFg by animateColorAsState(
        targetValue = if (crosshair.enabled) scheme.onPrimaryContainer else scheme.onSurfaceVariant,
        animationSpec = tween(220),
        label = "RogChStatusFg"
    )
    val previewOffsetX = (crosshair.offsetX * 0.22f).coerceIn(-28f, 28f).dp
    val previewOffsetY = (crosshair.offsetY * 0.22f).coerceIn(-22f, 22f).dp
    val stageShape = if (compact) RoundedCornerShape(18.dp) else azShape(26.dp)
    val stageBg = if (compact) scheme.surfaceContainer else scheme.surfaceContainerLow

    Surface(
        shape = stageShape,
        color = stageBg,
        border = BorderStroke(1.dp, scheme.outlineVariant.copy(alpha = 0.45f)),
        modifier = modifier
            .fillMaxWidth()
            .height(if (compact) 144.dp else 176.dp)
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            val axisColor = scheme.onSurface.copy(alpha = 0.14f)
            val dotColor = scheme.onSurface.copy(alpha = 0.11f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                val stepPx = 18.dp.toPx()
                val dotR = 1.dp.toPx()
                var y = stepPx / 2f
                while (y < size.height) {
                    var x = stepPx / 2f
                    while (x < size.width) {
                        drawCircle(color = dotColor, radius = dotR, center = Offset(x, y))
                        x += stepPx
                    }
                    y += stepPx
                }
                val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
                drawLine(
                    color = axisColor,
                    start = Offset(0f, size.height / 2f),
                    end = Offset(size.width, size.height / 2f),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = dash
                )
                drawLine(
                    color = axisColor,
                    start = Offset(size.width / 2f, 0f),
                    end = Offset(size.width / 2f, size.height),
                    strokeWidth = 1.dp.toPx(),
                    pathEffect = dash
                )
            }

            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .offset(x = previewOffsetX, y = previewOffsetY)
                    .alpha(if (crosshair.enabled) 1f else 0.42f)
            ) {
                CrosshairReticleCanvas(
                    crosshair = crosshair,
                    canvasSize = if (compact) 104.dp else 120.dp
                )
            }

            Row(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Surface(
                    shape = CircleShape,
                    color = statusBg,
                    modifier = Modifier.animateContentSize()
                ) {
                    AnimatedContent(
                        targetState = crosshair.enabled,
                        transitionSpec = { fadeIn(tween(180)) togetherWith fadeOut(tween(140)) },
                        label = "RogChStatusLabel"
                    ) { active ->
                        Text(
                            text = stringResource(if (active) R.string.common_active else R.string.common_off),
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                            color = statusFg,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                        )
                    }
                }

                val presetName = stringResource(crosshair.preset.labelRes)
                val xyTag = if (crosshair.offsetX != 0 || crosshair.offsetY != 0) {
                    " · ${formatSignedCoord(crosshair.offsetX)},${formatSignedCoord(crosshair.offsetY)}"
                } else {
                    ""
                }
                Surface(
                    shape = CircleShape,
                    color = scheme.surfaceContainerHigh.copy(alpha = 0.92f)
                ) {
                    Text(
                        text = "$presetName · ${crosshair.size.roundToInt()}dp · ${crosshair.opacity}%$xyTag",
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontWeight = FontWeight.SemiBold,
                            fontFeatureSettings = "tnum"
                        ),
                        color = scheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                    )
                }
            }
        }
    }
}

/**
 * 3x2 gallery of live vector reticle presets inspired by ROG Game Genie.
 */
@Composable
fun RogCrosshairPresetGrid(
    crosshair: SidePanelCrosshairState,
    enabled: Boolean,
    compact: Boolean = false,
    onSelectPreset: (RogCrosshairPreset) -> Unit,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    val presets = remember { RogCrosshairPreset.entries.toList() }
    val cardShape = if (compact) RoundedCornerShape(14.dp) else azShape(18.dp)

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        presets.chunked(3).forEach { rowPresets ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                rowPresets.forEach { preset ->
                    val selected = crosshair.preset == preset
                    val bg by animateColorAsState(
                        targetValue = if (selected) scheme.primaryContainer else scheme.surfaceContainerHigh,
                        animationSpec = tween(200),
                        label = "RogPresetBg"
                    )
                    val fg by animateColorAsState(
                        targetValue = if (selected) scheme.onPrimaryContainer else scheme.onSurface,
                        animationSpec = tween(200),
                        label = "RogPresetFg"
                    )
                    val scale by animateFloatAsState(
                        targetValue = if (selected) 1.02f else 1f,
                        animationSpec = spring(
                            dampingRatio = Spring.DampingRatioMediumBouncy,
                            stiffness = Spring.StiffnessMediumLow
                        ),
                        label = "RogPresetScale"
                    )
                    val borderColor by animateColorAsState(
                        targetValue = if (selected) scheme.primary else scheme.outlineVariant.copy(alpha = 0.35f),
                        animationSpec = tween(200),
                        label = "RogPresetBorder"
                    )
                    val previewState = remember(preset, crosshair.colorHex, crosshair.outline, crosshair.showDot, crosshair.showCross, crosshair.showCircle, crosshair.showAngle) {
                        crosshair.copy(
                            enabled = true,
                            style = preset.id,
                            size = 30f,
                            thickness = 3f,
                            gap = 6f,
                            opacity = 100
                        )
                    }

                    Surface(
                        shape = cardShape,
                        color = bg,
                        border = BorderStroke(if (selected) 1.5.dp else 1.dp, borderColor),
                        modifier = Modifier
                            .weight(1f)
                            .graphicsLayer {
                                scaleX = scale
                                scaleY = scale
                            }
                            .clip(cardShape)
                            .clickable(enabled = enabled) { onSelectPreset(preset) }
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(
                                    horizontal = if (compact) 6.dp else 8.dp,
                                    vertical = if (compact) 8.dp else 10.dp
                                ),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Box(
                                modifier = Modifier.size(if (compact) 38.dp else 44.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                CrosshairReticleCanvas(
                                    crosshair = previewState,
                                    canvasSize = if (compact) 36.dp else 42.dp
                                )
                            }
                            Text(
                                text = stringResource(preset.labelRes),
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium
                                ),
                                color = fg,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * Custom layer toggles revealed only when the user chooses the Custom preset.
 */
@Composable
fun RogCrosshairCustomLayersSection(
    crosshair: SidePanelCrosshairState,
    enabled: Boolean,
    compact: Boolean = false,
    onToggleLayer: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    AnimatedVisibility(
        visible = crosshair.preset == RogCrosshairPreset.CUSTOM,
        enter = expandVertically(tween(220)) + fadeIn(tween(180)),
        exit = shrinkVertically(tween(180)) + fadeOut(tween(140)),
        modifier = modifier.fillMaxWidth()
    ) {
        val layers = remember {
            listOf(
                Triple("showDot", R.string.crosshair_layer_dot, Icons.Rounded.FiberManualRecord),
                Triple("showCross", R.string.crosshair_layer_cross, Icons.Rounded.Add),
                Triple("showCircle", R.string.crosshair_layer_circle, Icons.Rounded.RadioButtonUnchecked),
                Triple("showAngle", R.string.crosshair_layer_angle, Icons.Rounded.KeyboardArrowUp)
            )
        }
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            layers.chunked(2).forEach { pair ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    pair.forEach { (key, labelRes, icon) ->
                        val active = when (key) {
                            "showDot" -> crosshair.showDot
                            "showCross" -> crosshair.showCross
                            "showCircle" -> crosshair.showCircle
                            "showAngle" -> crosshair.showAngle
                            else -> false
                        }
                        RogCrosshairToggleChip(
                            icon = icon,
                            title = stringResource(labelRes),
                            checked = active,
                            enabled = enabled,
                            compact = compact,
                            onClick = { onToggleLayer(key) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
            }
        }
    }
}

/**
 * High-visibility gaming color swatch strip + high-contrast dark outline toggle.
 */
@Composable
fun RogCrosshairColorAndOutlineSection(
    crosshair: SidePanelCrosshairState,
    enabled: Boolean,
    compact: Boolean = false,
    onSelectColor: (String) -> Unit,
    onToggleOutline: () -> Unit,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    val swatchSize = if (compact) 30.dp else 36.dp

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            ROG_CROSSHAIR_COLOR_PRESETS.forEach { (hex, swatchColor) ->
                val selected = crosshair.colorHex.equals(hex, ignoreCase = true)
                val scale by animateFloatAsState(
                    targetValue = if (selected) 1.14f else 1f,
                    animationSpec = spring(
                        dampingRatio = Spring.DampingRatioMediumBouncy,
                        stiffness = Spring.StiffnessMediumLow
                    ),
                    label = "RogSwatchScale"
                )
                val checkTint = if (swatchColor.luminance() > 0.45f) Color(0xFF141218) else Color.White
                val ringColor = if (selected) scheme.primary else scheme.outlineVariant.copy(alpha = 0.5f)

                Surface(
                    shape = CircleShape,
                    color = swatchColor,
                    border = BorderStroke(if (selected) 2.dp else 1.dp, ringColor),
                    modifier = Modifier
                        .size(swatchSize)
                        .graphicsLayer {
                            scaleX = scale
                            scaleY = scale
                        }
                        .clip(CircleShape)
                        .clickable(enabled = enabled) { onSelectColor(hex) }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        androidx.compose.animation.AnimatedVisibility(
                            visible = selected,
                            enter = fadeIn(tween(140)),
                            exit = fadeOut(tween(100))
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Check,
                                contentDescription = null,
                                tint = checkTint,
                                modifier = Modifier.size(if (compact) 15.dp else 18.dp)
                            )
                        }
                    }
                }
            }
        }

        RogCrosshairToggleChip(
            icon = Icons.Rounded.CropSquare,
            title = stringResource(R.string.crosshair_layer_outline),
            subtitle = if (compact) null else stringResource(R.string.crosshair_layer_outline_desc),
            checked = crosshair.outline,
            enabled = enabled,
            compact = compact,
            onClick = onToggleOutline,
            modifier = Modifier.fillMaxWidth()
        )
    }
}

/**
 * ROG Game Genie-style 4-way directional pad for fine pixel/dp X/Y position alignment
 * with press-and-hold auto-repeat and Center (0, 0) reset.
 */
@Composable
fun RogCrosshairPositionPad(
    crosshair: SidePanelCrosshairState,
    enabled: Boolean,
    compact: Boolean = false,
    onNudge: (dx: Int, dy: Int) -> Unit,
    onResetOffset: () -> Unit,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    val isCentered = crosshair.offsetX == 0 && crosshair.offsetY == 0
    val padButtonSize = 44.dp

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = stringResource(R.string.crosshair_position_title),
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = scheme.onSurface
            )
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = scheme.surfaceContainerHigh
            ) {
                Text(
                    text = "X ${formatSignedCoord(crosshair.offsetX)}  ·  Y ${formatSignedCoord(crosshair.offsetY)}",
                    style = MaterialTheme.typography.labelMedium.copy(
                        fontWeight = FontWeight.Bold,
                        fontFeatureSettings = "tnum"
                    ),
                    color = if (isCentered) scheme.onSurfaceVariant else scheme.primary,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                )
            }
        }

        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            RepeatingNudgeButton(
                icon = Icons.Rounded.KeyboardArrowUp,
                contentDesc = stringResource(R.string.crosshair_cd_move_up),
                enabled = enabled,
                size = padButtonSize,
                onTrigger = { onNudge(0, -1) }
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                RepeatingNudgeButton(
                    icon = Icons.Rounded.KeyboardArrowLeft,
                    contentDesc = stringResource(R.string.crosshair_cd_move_left),
                    enabled = enabled,
                    size = padButtonSize,
                    onTrigger = { onNudge(-1, 0) }
                )
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = if (isCentered) scheme.surfaceContainerHigh else scheme.secondaryContainer,
                    contentColor = if (isCentered) scheme.onSurfaceVariant else scheme.onSecondaryContainer,
                    modifier = Modifier
                        .defaultMinSize(minWidth = if (compact) 74.dp else 84.dp, minHeight = padButtonSize)
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(enabled = enabled && !isCentered, onClick = onResetOffset)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.MyLocation,
                            contentDescription = null,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(modifier = Modifier.width(5.dp))
                        Text(
                            text = stringResource(R.string.crosshair_position_reset),
                            style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                            maxLines = 1
                        )
                    }
                }
                RepeatingNudgeButton(
                    icon = Icons.Rounded.KeyboardArrowRight,
                    contentDesc = stringResource(R.string.crosshair_cd_move_right),
                    enabled = enabled,
                    size = padButtonSize,
                    onTrigger = { onNudge(1, 0) }
                )
            }
            RepeatingNudgeButton(
                icon = Icons.Rounded.KeyboardArrowDown,
                contentDesc = stringResource(R.string.crosshair_cd_move_down),
                enabled = enabled,
                size = padButtonSize,
                onTrigger = { onNudge(0, 1) }
            )
        }
    }
}

/**
 * Geometry and opacity slider block with conditional Reset chip.
 */
@Composable
fun RogCrosshairGeometrySliders(
    crosshair: SidePanelCrosshairState,
    enabled: Boolean,
    compact: Boolean = false,
    onSizeChange: (Float) -> Unit,
    onThicknessChange: (Float) -> Unit,
    onGapChange: (Float) -> Unit,
    onOpacityChange: (Int) -> Unit,
    onResetGeometry: () -> Unit,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    val isDefaultGeometry = crosshair.size.roundToInt() == 28 &&
        ((crosshair.thickness * 2f).roundToInt() == 5) &&
        crosshair.gap.roundToInt() == 6 &&
        crosshair.opacity == 95

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(if (compact) 8.dp else 10.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 28.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = stringResource(R.string.crosshair_geometry_thickness),
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = scheme.onSurface
            )
            AnimatedVisibility(
                visible = enabled && !isDefaultGeometry,
                enter = fadeIn(tween(160)),
                exit = fadeOut(tween(120))
            ) {
                Surface(
                    shape = CircleShape,
                    color = scheme.secondaryContainer,
                    contentColor = scheme.onSecondaryContainer,
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(onClick = onResetGeometry)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.RestartAlt,
                            contentDescription = null,
                            modifier = Modifier.size(14.dp)
                        )
                        Text(
                            text = stringResource(R.string.common_reset),
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold)
                        )
                    }
                }
            }
        }

        RogSliderRow(
            label = stringResource(R.string.crosshair_size),
            valueText = "${crosshair.size.roundToInt()}dp",
            value = crosshair.size,
            valueRange = 12f..64f,
            enabled = enabled,
            onValueChange = onSizeChange
        )
        val thickText = if (crosshair.thickness % 1f == 0f) {
            "${crosshair.thickness.roundToInt()}dp"
        } else {
            "${crosshair.thickness}dp"
        }
        RogSliderRow(
            label = stringResource(R.string.crosshair_thickness),
            valueText = thickText,
            value = crosshair.thickness,
            valueRange = 1f..6f,
            enabled = enabled,
            onValueChange = { raw ->
                onThicknessChange(((raw * 2f).roundToInt() / 2f).coerceIn(1f, 6f))
            }
        )
        RogSliderRow(
            label = stringResource(R.string.crosshair_center_gap),
            valueText = "${crosshair.gap.roundToInt()}dp",
            value = crosshair.gap,
            valueRange = 0f..24f,
            enabled = enabled,
            onValueChange = onGapChange
        )
        RogSliderRow(
            label = stringResource(R.string.crosshair_opacity),
            valueText = "${crosshair.opacity}%",
            value = crosshair.opacity.toFloat(),
            valueRange = 25f..100f,
            enabled = enabled,
            onValueChange = { v -> onOpacityChange(v.roundToInt().coerceIn(25, 100)) }
        )
    }
}

@Composable
private fun RogSliderRow(
    label: String,
    valueText: String,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    enabled: Boolean,
    onValueChange: (Float) -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
                color = scheme.onSurface
            )
            Surface(
                shape = RoundedCornerShape(8.dp),
                color = scheme.surfaceContainerHigh
            ) {
                Text(
                    text = valueText,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontWeight = FontWeight.Bold,
                        fontFeatureSettings = "tnum"
                    ),
                    color = scheme.primary,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                )
            }
        }
        ZenithSlider(
            value = value,
            onValueChange = onValueChange,
            onValueChangeFinished = {},
            valueRange = valueRange,
            enabled = enabled
        )
    }
}

@Composable
private fun RogCrosshairToggleChip(
    icon: ImageVector,
    title: String,
    checked: Boolean,
    enabled: Boolean,
    compact: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null
) {
    val scheme = MaterialTheme.colorScheme
    val containerColor by animateColorAsState(
        targetValue = if (checked) scheme.secondaryContainer else scheme.surfaceContainerHigh,
        animationSpec = tween(180),
        label = "RogToggleBg"
    )
    val contentColor by animateColorAsState(
        targetValue = if (checked) scheme.onSecondaryContainer else scheme.onSurface,
        animationSpec = tween(180),
        label = "RogToggleFg"
    )
    val shape = if (compact) RoundedCornerShape(14.dp) else azShape(18.dp)

    Surface(
        shape = shape,
        color = containerColor,
        modifier = modifier
            .clip(shape)
            .clickable(enabled = enabled, onClick = onClick)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = if (compact) 10.dp else 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (checked) scheme.primary else scheme.onSurfaceVariant,
                modifier = Modifier.size(18.dp)
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = contentColor,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (subtitle != null) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodySmall,
                        color = contentColor.copy(alpha = 0.74f),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            if (checked) {
                Icon(
                    imageVector = Icons.Rounded.Check,
                    contentDescription = null,
                    tint = scheme.primary,
                    modifier = Modifier.size(16.dp)
                )
            }
        }
    }
}

@Composable
private fun RepeatingNudgeButton(
    icon: ImageVector,
    contentDesc: String,
    enabled: Boolean,
    size: androidx.compose.ui.unit.Dp,
    onTrigger: () -> Unit
) {
    val scheme = MaterialTheme.colorScheme
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val latestTrigger by rememberUpdatedState(onTrigger)
    val latestEnabled by rememberUpdatedState(enabled)
    val shape = RoundedCornerShape(14.dp)

    Surface(
        shape = shape,
        color = scheme.surfaceContainerHigh,
        contentColor = if (enabled) scheme.onSurface else scheme.onSurfaceVariant.copy(alpha = 0.45f),
        modifier = Modifier
            .size(size)
            .clip(shape)
            .then(
                if (enabled) {
                    Modifier.gamepadFocusOutline(
                        shape = shape,
                        onActivate = {
                            if (latestEnabled) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                latestTrigger()
                            }
                        }
                    )
                } else Modifier
            )
            .semantics {
                role = Role.Button
                contentDescription = contentDesc
                onClick {
                    if (latestEnabled) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        latestTrigger()
                        true
                    } else {
                        false
                    }
                }
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = true)
                    if (!latestEnabled) {
                        waitForUpOrCancellation()
                        return@awaitEachGesture
                    }
                    var repeated = false
                    val repeatJob = scope.launch {
                        delay(260L)
                        while (latestEnabled) {
                            repeated = true
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            latestTrigger()
                            delay(55L)
                        }
                    }
                    try {
                        val up = waitForUpOrCancellation()
                        if (up != null && !up.isConsumed && !repeated && latestEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            latestTrigger()
                        }
                    } finally {
                        repeatJob.cancel()
                    }
                }
            }
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                modifier = Modifier.size(22.dp)
            )
        }
    }
}

private fun formatSignedCoord(value: Int): String = when {
    value > 0 -> "+$value"
    else -> "$value"
}
