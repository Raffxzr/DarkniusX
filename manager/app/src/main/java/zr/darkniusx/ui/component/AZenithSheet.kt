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

package zr.darkniusx.ui.component

import zr.darkniusx.ui.theme.LocalLiquidGlassEnabled
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.azShapeCorners
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.theme.isReducedMotionEnabled
import zr.darkniusx.ui.theme.liquidGlassChrome
import zr.darkniusx.ui.theme.rememberLiquidGlassPalette

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.material3.Surface
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.ColumnScope
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.material3.Material3
import dev.chrisbanes.haze.blur.hazeBlur
import zr.darkniusx.ui.theme.ACCENT_TINT_BLUR
import zr.darkniusx.ui.theme.accentTint
import zr.darkniusx.ui.util.tapHaptic

enum class SheetRowStyle(val isSelectable: Boolean) {
    /** Tap-to-run list. */
    Action(false),

    /** Radio group, one selected row. */
    SingleSelect(true),

    /** Checkbox group, any number selected. */
    MultiSelect(true),
}

data class SheetItem(
    val label: String,
    val summary: String? = null,
    val icon: ImageVector? = null,
    @DrawableRes val iconRes: Int? = null,
    val selected: Boolean = false,
    val enabled: Boolean = true,
    /** Crossfade the label through a blur when the option text changes. */
    val animateLabel: Boolean = false,
)

/** Shared modal bottom sheet; uses [HazeInput.Backdrop] since its dialog window cannot sample page [HazeInput.Sources]. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AZenithSheet(
    show: Boolean,
    onDismiss: () -> Unit,
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    style: SheetRowStyle = SheetRowStyle.Action,
    onItemClick: (Int) -> Unit = {},
    items: List<SheetItem> = emptyList(),
    externalHideRequest: Boolean = false,
    onExternalHideConsumed: () -> Unit = {},
) {
    AZenithSheet(
        show = show,
        onDismiss = onDismiss,
        title = title,
        modifier = modifier,
        subtitle = subtitle,
        titleBlurBoxed = false,
        style = style,
        onItemClick = onItemClick,
        items = items,
        content = null,
        externalHideRequest = externalHideRequest,
        onExternalHideConsumed = onExternalHideConsumed,
    )
}

/** Free-form content variant of [AZenithSheet]; caller owns scrolling while the sheet handles navigation bar padding. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AZenithSheetContent(
    show: Boolean,
    onDismiss: () -> Unit,
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    titleBlurBoxed: Boolean = false,
    content: @Composable ColumnScope.(dismiss: () -> Unit) -> Unit,
    externalHideRequest: Boolean = false,
    onExternalHideConsumed: () -> Unit = {},
) {
    AZenithSheet(
        show = show,
        onDismiss = onDismiss,
        title = title,
        modifier = modifier,
        subtitle = subtitle,
        titleBlurBoxed = titleBlurBoxed,
        style = SheetRowStyle.Action,
        onItemClick = {},
        items = emptyList(),
        content = content,
        externalHideRequest = externalHideRequest,
        onExternalHideConsumed = onExternalHideConsumed,
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AZenithSheet(
    show: Boolean,
    onDismiss: () -> Unit,
    title: String,
    modifier: Modifier,
    subtitle: String?,
    titleBlurBoxed: Boolean,
    style: SheetRowStyle,
    onItemClick: (Int) -> Unit,
    items: List<SheetItem>,
    content: (@Composable ColumnScope.(dismiss: () -> Unit) -> Unit)?,
    externalHideRequest: Boolean = false,
    onExternalHideConsumed: () -> Unit = {},
) {
    if (!show) return

    val scope = rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    val isLiquidGlass = LocalLiquidGlassEnabled.current
    val isBlurEnabled = LocalAppBlurEnabled.current || isLiquidGlass
    val glassPalette = rememberLiquidGlassPalette()
    val reducedMotion = remember(context) { isReducedMotionEnabled(context) }
    val hazeState = LocalAppHazeState.current
    val sheetState = rememberBottomSheetState(initialValue = SheetValue.Hidden)
    val currentOnDismiss by rememberUpdatedState(onDismiss)

    val bloomScale = remember { Animatable(if (isLiquidGlass && !reducedMotion) 0.95f else 1f) }
    LaunchedEffect(show, isLiquidGlass, reducedMotion) {
        if (show && isLiquidGlass && !reducedMotion) {
            bloomScale.snapTo(0.95f)
            bloomScale.animateTo(
                targetValue = 1f,
                animationSpec = spring(
                    dampingRatio = Spring.DampingRatioMediumBouncy,
                    stiffness = Spring.StiffnessMediumLow
                )
            )
        } else {
            bloomScale.snapTo(1f)
        }
    }

    // For programmatic/in-content dismissal only; scrim/drag already hides before onDismissRequest.
    val hideSheet: (() -> Unit) -> Unit = hideSheet@{ afterHide ->
        if (sheetState.targetValue == SheetValue.Hidden) return@hideSheet
        scope.launch {
            try {
                sheetState.hide()
            } catch (_: CancellationException) {
                // Hide was cancelled (scope disposed, etc.); do not run callbacks.
                return@launch
            }
            if (!sheetState.isVisible) {
                currentOnDismiss()
                afterHide()
            }
        }
    }
    LaunchedEffect(externalHideRequest) {
        if (externalHideRequest && show) {
            hideSheet { onExternalHideConsumed() }
        }
    }
    val dismissSheet: () -> Unit = { hideSheet {} }

    val shape = azShapeCorners(topStart = 28.dp, topEnd = 28.dp)
    val pers = currentPersonalization()
    val sheetSurface = rememberSheetSurface(style)
    val scheme = MaterialTheme.colorScheme

    ModalBottomSheet(
        // Do not call sheetState.hide() here: M3 already hid before invoking this, and hiding again races teardown.
        onDismissRequest = currentOnDismiss,
        sheetState = sheetState,
        // Paint base color on the sheet Surface so spring overshoot on open does not reveal a bottom gap.
        // When blur is on, HazeInput.Backdrop draws over this base on the content Column.
        containerColor = if (isLiquidGlass) glassPalette.chromeFill else sheetSurface.base,
        scrimColor = if (scheme.surfaceContainerLowest == Color.Black) Color.Black.copy(alpha = 0.5f) else scheme.scrim.copy(alpha = 0.32f),
        shape = shape,
        dragHandle = null,
        // Dialog window does not inherit activity bar appearance; force light icons over the dark sheet surface.
        properties = ModalBottomSheetProperties(
            isAppearanceLightStatusBars = false,
            isAppearanceLightNavigationBars = false,
        ),
        // Status bar only so nav-bar inset stays inside the styled Column instead of cutting the sheet short.
        contentWindowInsets = { WindowInsets.statusBars }
    ) {
        Column(
            modifier = modifier
                .fillMaxWidth()
                .then(
                    if (isLiquidGlass && !reducedMotion) {
                        Modifier.graphicsLayer {
                            scaleX = bloomScale.value
                            scaleY = bloomScale.value
                        }
                    } else Modifier
                )
                .then(
                    if (isLiquidGlass) {
                        val topRadius = 28.dp * pers.cornerMultiplier
                        Modifier.liquidGlassChrome(
                            shape = shape,
                            cornerRadiusDp = topRadius,
                            hazeState = if (isBlurEnabled) hazeState else null,
                            useBackdropInput = true,
                            blurRadius = 28.dp,
                            elevated = true,
                            topStartRadiusDp = topRadius,
                            topEndRadiusDp = topRadius,
                            bottomEndRadiusDp = 0.dp,
                            bottomStartRadiusDp = 0.dp
                        )
                    } else {
                        Modifier
                            .clip(shape)
                            .sheetSurface(isBlurEnabled, hazeState, sheetSurface)
                    }
                )
                .gamepadKeyWatch()
                .tapHaptic()
                .navigationBarsPadding()
        ) {
            // Custom drag handle sized for the wider 28dp sheet corner radius.
            Box(
                modifier = Modifier
                    .align(Alignment.CenterHorizontally)
                    .padding(top = 12.dp, bottom = 4.dp)
                    .width(32.dp)
                    .height(4.dp)
                    .background(
                        MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f),
                        CircleShape
                    )
            )

            if (titleBlurBoxed && isBlurEnabled) {
                SolidSectionBox(
                    shape = azShape(24.dp),
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 8.dp),
                    contentPadding = PaddingValues(14.dp),
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.headlineSmall,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    if (subtitle != null) {
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(top = 2.dp),
                        )
                    }
                }
            } else {
                Text(
                    text = title,
                    style = MaterialTheme.typography.headlineSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                    modifier = Modifier.padding(start = 24.dp, end = 24.dp, top = 4.dp),
                )
                if (subtitle != null) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 4.dp),
                    )
                }
            }

            if (content != null) {
                content(dismissSheet)
            } else {
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 520.dp),
                    contentPadding = PaddingValues(
                        start = 16.dp,
                        end = 16.dp,
                        top = 8.dp,
                        bottom = 16.dp,
                    ),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    itemsIndexed(items) { index, sheetItem ->
                        // Outer rows round outer corners and inner rows stay square so lazy items read as one grouped surface.
                        SheetRow(
                            item = sheetItem,
                            style = style,
                            groupFill = if (isLiquidGlass) glassPalette.cardFill else sheetSurface.group,
                            paintsGroupFill = true,
                            first = index == 0,
                            last = index == items.lastIndex,
                            onClick = {
                                if (style != SheetRowStyle.MultiSelect) {
                                    // Start closing immediately and fire the action in parallel instead of waiting for hide.
                                    hideSheet {}
                                    onItemClick(index)
                                } else {
                                    onItemClick(index)
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}

@Immutable
private data class SheetSurface(val base: Color, val group: Color)

/** Lifts surfaceContainerLow toward the theme accent (MD3 level 1) so sheets keep the theme hue. */
@Composable
private fun rememberSheetBase(): Color {
    val scheme = MaterialTheme.colorScheme
    return remember(scheme) {
        val seed = scheme.primary.takeIf { it != scheme.surface } ?: scheme.surfaceTint
        scheme.surfaceContainerLow.tonalElevation(seed, TINT_MD3_LEVEL_1)
    }
}

@Composable
private fun rememberSheetSurface(style: SheetRowStyle): SheetSurface {
    val base = rememberSheetBase()
    val scheme = MaterialTheme.colorScheme
    return remember(scheme, style, base) {
        val seed = scheme.primary.takeIf { it != scheme.surface } ?: scheme.surfaceTint
        SheetSurface(
            base = base,
            group = scheme.surfaceContainerLow.tonalElevation(seed, TINT_MD3_LEVEL_1 + TINT_MD3_LEVEL_1),
        )
    }
}

@Composable
private fun Modifier.sheetSurface(
    isBlurEnabled: Boolean,
    hazeState: HazeState?,
    surface: SheetSurface,
): Modifier {
    val base = surface.base

    return if (isBlurEnabled && hazeState != null) {
        this.hazeBlur(
            input = HazeInput.Backdrop(hazeState),
            style = HazeBlurStyle.Material3(
                containerColor = base.copy(alpha = 0.35f).accentTint(ACCENT_TINT_BLUR)
            ) { blurRadius(24.dp) }
        )
    } else {
        this
    }
}

/** Opaque rounded card sitting on a blurred sheet body so section content stays legible without blurring itself. */
@Composable
fun SolidSectionBox(
    shape: Shape,
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(12.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    val fill = rememberSheetBase()

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(fill, shape)
            .padding(contentPadding),
        content = content,
    )
}

/** MD3 elevation level 1 tint strength for modal bottom sheets. */
private const val TINT_MD3_LEVEL_1 = 0.05f

/** MD3's elevation overlay, expressed as a lerp toward [tint]. */
private fun Color.tonalElevation(tint: Color, strength: Float): Color = Color(
    red = red + (tint.red - red) * strength,
    green = green + (tint.green - green) * strength,
    blue = blue + (tint.blue - blue) * strength,
    alpha = alpha,
)

@Composable
private fun SheetRow(
    item: SheetItem,
    style: SheetRowStyle,
    groupFill: Color,
    paintsGroupFill: Boolean,
    first: Boolean,
    last: Boolean,
    onClick: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val selectable = style.isSelectable
    val selected = item.selected && selectable

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(rowShape(first && paintsGroupFill, last && paintsGroupFill))
            .background(
                when {
                    selected -> scheme.secondaryContainer
                    paintsGroupFill -> groupFill
                    else -> Color.Transparent
                }
            )
            .gamepadFocusOutline(shape = rowShape(first && paintsGroupFill, last && paintsGroupFill), onActivate = onClick)
            .clickable(enabled = item.enabled, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (item.iconRes != null) {
            Surface(
                shape = azShape(12.dp),
                color = scheme.primary.copy(alpha = 0.12f),
                modifier = Modifier.size(36.dp)
            ) {
                Icon(
                    painter = painterResource(id = item.iconRes),
                    contentDescription = null,
                    tint = scheme.primary,
                    modifier = Modifier
                        .padding(7.dp)
                        .size(22.dp)
                )
            }
            Spacer(modifier = Modifier.width(16.dp))
        } else if (item.icon != null) {
            SmallLeadingIcon(icon = item.icon)
            Spacer(modifier = Modifier.width(16.dp))
        }

        Column(modifier = Modifier.weight(1f)) {
            val labelStyle = MaterialTheme.typography.bodyLarge.copy(
                fontWeight = if (selected) FontWeight.Medium else FontWeight.Normal
            )
            val labelColor = when {
                !item.enabled -> scheme.onSurfaceVariant
                selected -> scheme.onSecondaryContainer
                else -> scheme.onSurface
            }
            if (item.animateLabel) {
                BlurCrossfadeText(
                    text = item.label,
                    style = labelStyle,
                    color = labelColor
                )
            } else {
                Text(
                    text = item.label,
                    style = labelStyle,
                    color = labelColor,
                )
            }
            if (item.summary != null) {
                Text(
                    text = item.summary,
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.onSurfaceVariant,
                )
            }
        }

        when (style) {
            SheetRowStyle.SingleSelect -> RowRadioIndicator(selected = selected)
            SheetRowStyle.MultiSelect -> Checkbox(
                checked = item.selected,
                onCheckedChange = null,
                colors = CheckboxDefaults.colors(
                    checkedColor = scheme.primary,
                    uncheckedColor = scheme.onSurfaceVariant,
                ),
            )
            SheetRowStyle.Action -> if (item.selected) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = null,
                    tint = scheme.primary,
                    modifier = Modifier.size(20.dp),
                )
            }
        }
    }
}

@Composable
private fun RowRadioIndicator(selected: Boolean) {
    val scheme = MaterialTheme.colorScheme
    val ring = if (selected) scheme.primary else scheme.onSurfaceVariant
    val dot = if (selected) scheme.primary else scheme.outline

    Box(
        modifier = Modifier.size(20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(20.dp)) {
            val stroke = 2.dp.toPx()
            val ringInset = stroke / 2f
            val center = size.width / 2f

            drawCircle(
                color = ring,
                radius = center - ringInset,
                style = Stroke(width = stroke),
            )
            if (selected) {
                // MD3's selected dot fills 60% of the ring's inner diameter.
                drawCircle(color = dot, radius = center * 0.3f)
            }
        }
    }
}

@Composable
@ReadOnlyComposable
private fun rowShape(first: Boolean, last: Boolean): Shape {
    val m = currentPersonalization().cornerMultiplier
    return RoundedCornerShape(
        topStart = if (first) 20.dp * m else 0.dp,
        topEnd = if (first) 20.dp * m else 0.dp,
        bottomStart = if (last) 20.dp * m else 0.dp,
        bottomEnd = if (last) 20.dp * m else 0.dp,
    )
}
