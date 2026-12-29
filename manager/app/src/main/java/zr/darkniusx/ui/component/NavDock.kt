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

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.roundToInt
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.hazeBlur
import dev.chrisbanes.haze.blur.material3.Material3
import zr.darkniusx.NavItem
import zr.darkniusx.R
import zr.darkniusx.ui.theme.LocalLiquidGlassEnabled
import zr.darkniusx.ui.theme.isReducedMotionEnabled
import zr.darkniusx.ui.theme.liquidGlassChrome
import zr.darkniusx.ui.theme.liquidGlassLens
import zr.darkniusx.ui.theme.rememberLiquidGlassPalette

/** Shared expand/collapse state read by both the dock and pager pages for end-edge clearance. */
object NavDockState {
    var expanded by mutableStateOf(true)
}

/** Page action rendered at the bottom of the dock while the owning page retains its dialog/sheet state. */
data class NavDockAction(
    val icon: ImageVector,
    val contentDescription: String,
    val onClick: () -> Unit,
    val badgeCount: Int = 0,
    val highlighted: Boolean = false,
    // Draws Triangle/Y badge when true (top action), Square/X when false (search).
    val topActionBadge: Boolean = false
)

/** Active page's dock actions; written upward by the visible pager page since the dock is an ancestor. */
private object NavDockActions {
    var current: List<NavDockAction> by mutableStateOf(emptyList())
}

/** Publishes [actions] to the dock only while [LocalIsCurrentPagerPage] is true, since the pager composes all four pages. */
@Composable
fun PublishNavDockActions(actions: List<NavDockAction>) {
    val visible = LocalIsCurrentPagerPage.current
    SideEffect {
        if (visible) NavDockActions.current = actions
    }
    DisposableEffect(visible) {
        onDispose { if (visible) NavDockActions.current = emptyList() }
    }
}

/** True for the active pager page; defaults to true so standalone screens read as visible. */
val LocalIsCurrentPagerPage = compositionLocalOf { true }

@Composable
fun CurrentPagerPage(current: Boolean, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalIsCurrentPagerPage provides current, content = content)
}

/**
 * Full-height landscape navigation dock laid out beside the pager on the end edge.
 * Hosts destinations plus the active page's actions so landscape screens can drop their top app bar.
 */
@Composable
fun NavDock(
    items: List<NavItem>,
    selectedRoute: String,
    title: String,
    onItemSelected: (String) -> Unit,
    modifier: Modifier = Modifier,
    interactive: Boolean = true,
    blurring: Boolean = false,
    isLiquidGlassEnabled: Boolean = LocalLiquidGlassEnabled.current,
    accentPanel: Boolean = false,
    scale: Float = 1f,
    spacing: Float = 1f,
    cornerFraction: Float = 1f,
    labels: Boolean = true,
    hazeState: HazeState? = null
) {
    val scheme = MaterialTheme.colorScheme
    val context = LocalContext.current
    val reducedMotion = remember(context) { isReducedMotionEnabled(context) }
    val glassPalette = rememberLiquidGlassPalette()
    val expanded = NavDockState.expanded
    var pressedRowCount by remember { mutableIntStateOf(0) }
    val dockLensBloom by animateFloatAsState(
        targetValue = if (isLiquidGlassEnabled && pressedRowCount > 0) 1f else 0f,
        animationSpec = if (reducedMotion) {
            snap()
        } else {
            spring(
                dampingRatio = Spring.DampingRatioMediumBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        },
        label = "dockLiquidBloom"
    )
    // End-side only so a start-edge cutout never pads the dock's inner edge.
    // Avoids safeDrawing because the IME should not push the navigation dock upward.
    val safeInsets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        .only(WindowInsetsSides.Top + WindowInsetsSides.Bottom + WindowInsetsSides.End)
    val endInset = safeInsets.asPaddingValues()
        .calculateEndPadding(LocalLayoutDirection.current)
    // Keep as State so .layout reads it without recomposing the dock subtree each frame.
    // Adding endInset extends surface/blur behind the nav bar/cutout while inner padding preserves usable width.
    val panelWidth = animateDpAsState(
        targetValue = (if (expanded) NAV_DOCK_WIDTH * scale else NAV_DOCK_HANDLE_WIDTH) + endInset,
        animationSpec = MotionScheme.expressive().defaultSpatialSpec(),
        label = "dockWidth"
    )
    // Leave background transparent while blurring so the haze layer owns the tint.
    val panelColor = when {
        isLiquidGlassEnabled || blurring -> Color.Transparent
        accentPanel -> scheme.primaryContainer
        else -> scheme.surfaceContainer
    }
    val selectedIndex = items.indexOfFirst { it.route == selectedRoute }
    val rowHeight = (if (labels) NAV_DOCK_ROW_HEIGHT else NAV_DOCK_ROW_HEIGHT_COMPACT) * scale
    val rowGap = NAV_DOCK_ROW_GAP * scale * spacing
    // Single row-unit value drives both pill offset and stretch so they stay in sync.
    val pillPosition by animateFloatAsState(
        targetValue = selectedIndex.toFloat(),
        animationSpec = if (reducedMotion) {
            snap()
        } else {
            spring(
                dampingRatio = Spring.DampingRatioMediumBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        },
        label = "dockPillPosition"
    )
    // Use translucent pill fill under blur to match the portrait bar.
    val pillFill = if (blurring) scheme.primary.copy(alpha = 0.25f) else scheme.primary
    val rowSelectedContent = if (isLiquidGlassEnabled || blurring) scheme.primary else scheme.onPrimary
    val rowContent = if (!isLiquidGlassEnabled && accentPanel) scheme.onPrimaryContainer else scheme.onSurfaceVariant
    val rowShape = RoundedCornerShape(percent = (cornerFraction.coerceIn(0f, 1f) * 100).toInt())
    val hairlineColor = if (isLiquidGlassEnabled) glassPalette.hairline else scheme.outlineVariant.copy(alpha = 0.6f)

    Box(
        modifier = modifier
            // Exclude the dock and its child rows from D-pad focus.
            .gamepadNotFocusable()
            .layout { measurable, constraints ->
                val width = panelWidth.value.roundToPx().coerceIn(0, constraints.maxWidth)
                val placeable = measurable.measure(
                    constraints.copy(minWidth = width, maxWidth = width)
                )
                layout(placeable.width, placeable.height) { placeable.place(0, 0) }
            }
            .then(
                when {
                    isLiquidGlassEnabled -> Modifier.liquidGlassChrome(
                        shape = RectangleShape,
                        cornerRadiusDp = 0.dp,
                        hazeState = if (blurring) hazeState else null,
                        blurRadius = 28.dp,
                        pressProgress = dockLensBloom * 0.4f
                    )
                    blurring && hazeState != null -> Modifier.hazeBlur(
                        input = HazeInput.Sources(hazeState),
                        style = HazeBlurStyle.Material3(
                            containerColor = scheme.surfaceContainer.copy(alpha = 0.4f)
                        ) { blurRadius(24.dp) }
                    )
                    else -> Modifier.background(panelColor)
                }
            )
    ) {
        if (!expanded) {
            // Collapsed panel acts as a full-height expand handle.
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .innerEdgeHairline(hairlineColor)
                    .windowInsetsPadding(safeInsets)
                    .focusProperties { canFocus = false }
                    .then(
                        if (interactive) Modifier.clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { NavDockState.expanded = true }
                        ) else Modifier
                    ),
                contentAlignment = Alignment.Center
            ) {
                DockIconButton(
                    icon = Icons.Rounded.ChevronLeft,
                    contentDescription = stringResource(R.string.cd_menu),
                    tint = scheme.onSurfaceVariant,
                    interactive = interactive,
                    scale = scale,
                    onClick = { NavDockState.expanded = true }
                )
            }
            return@Box
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .innerEdgeHairline(hairlineColor)
                .windowInsetsPadding(safeInsets)
                .padding(horizontal = NAV_DOCK_SIDE_PAD * scale)
                .padding(
                    top = NAV_DOCK_VERTICAL_PAD * scale,
                    bottom = NAV_DOCK_BOTTOM_PAD * scale
                )
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(NAV_DOCK_HEADER_HEIGHT * scale)
                    .clip(rowShape)
                    .then(
                        if (interactive) Modifier.clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { NavDockState.expanded = false }
                        ) else Modifier
                    )
                    .padding(start = 8.dp, end = 2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.Center
                ) {
                    Text(
                        text = stringResource(R.string.app_name),
                        style = MaterialTheme.typography.labelMedium,
                        color = scheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        color = scheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                DockIconButton(
                    icon = Icons.Rounded.ChevronRight,
                    contentDescription = stringResource(R.string.cd_menu),
                    tint = scheme.onSurfaceVariant,
                    interactive = interactive,
                    scale = scale,
                    onClick = { NavDockState.expanded = false }
                )
            }

            // Scroll only destinations so the page actions stay pinned at the bottom.
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(top = 8.dp),
                verticalArrangement = Arrangement.spacedBy(rowGap)
            ) {
                // Keep L1/R1 hints inside the scroll column so they stay adjacent to the first and last rows.
                GamepadShoulderHint(left = true)

                Box(modifier = Modifier.fillMaxWidth()) {
                    // Hide only the pill on subscreen routes not in items; keep rows visible to navigate back.
                    if (selectedIndex >= 0) {
                        val clampedCorner = cornerFraction.coerceIn(0f, 1f)
                        val pillCornerDp = (rowHeight / 2) * if (isLiquidGlassEnabled) clampedCorner else 1f
                        val pillShape = RoundedCornerShape(pillCornerDp)
                        // Distance to nearest row (0 when settled), used to stretch the pill mid-travel.
                        val travel = if (reducedMotion) 0f else abs(pillPosition - pillPosition.roundToInt())
                        val travelNorm = (travel * 2f).coerceIn(0f, 1f)
                        val stretchFactor = if (isLiquidGlassEnabled) NAV_DOCK_PILL_STRETCH * 1.6f else NAV_DOCK_PILL_STRETCH
                        val stretch = (stretchFactor * travelNorm).dp
                        val pillHeight = rowHeight + stretch
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(pillHeight)
                                .offset {
                                    // Center on animated position so stretch expands symmetrically.
                                    val centre = ((rowHeight + rowGap) * pillPosition + rowHeight / 2).toPx()
                                    IntOffset(x = 0, y = (centre - pillHeight.toPx() / 2f).roundToInt())
                                }
                                .then(
                                    if (isLiquidGlassEnabled) {
                                        val sX = if (reducedMotion) 1f else (1f - 0.04f * travelNorm) * (1f + 0.035f * dockLensBloom)
                                        val sY = if (reducedMotion) 1f else 1f + 0.045f * dockLensBloom
                                        Modifier
                                            .graphicsLayer {
                                                scaleX = sX
                                                scaleY = sY
                                            }
                                            .liquidGlassLens(
                                                shape = pillShape,
                                                cornerRadiusDp = pillCornerDp,
                                                stretch = travelNorm,
                                                bloom = dockLensBloom
                                            )
                                    } else {
                                        Modifier
                                            .clip(pillShape)
                                            .background(pillFill)
                                    }
                                )
                        )
                    }
                    // Rows sit above the pill and tint their own foreground instead of duplicating selected labels.
                    Column(verticalArrangement = Arrangement.spacedBy(rowGap)) {
                        items.forEachIndexed { index, item ->
                            DockRow(
                                icon = item.icon,
                                title = stringResource(item.labelRes),
                                selected = index == selectedIndex,
                                selectedContent = rowSelectedContent,
                                content = rowContent,
                                interactive = interactive,
                                scale = scale,
                                compact = !labels,
                                onPressedChanged = { pressed ->
                                    pressedRowCount = (pressedRowCount + if (pressed) 1 else -1).coerceAtLeast(0)
                                },
                                onClick = { onItemSelected(item.route) }
                            )
                        }
                        GamepadShoulderHint(left = false)
                    }
                }
            }

            val actions = NavDockActions.current
            if (actions.isNotEmpty()) {
                HorizontalDivider(
                    color = scheme.outlineVariant.copy(alpha = 0.5f),
                    thickness = 1.dp
                )
                DockActionBar(
                    actions = actions,
                    content = rowContent,
                    highlight = scheme.primary,
                    interactive = interactive,
                    shape = rowShape,
                    scale = scale
                )
            }
        }
    }
}

@Composable
private fun DockActionBar(
    actions: List<NavDockAction>,
    content: Color,
    highlight: Color,
    interactive: Boolean,
    shape: Shape,
    scale: Float
) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(top = NAV_DOCK_ROW_GAP * scale * 2f),
        verticalArrangement = Arrangement.spacedBy(NAV_DOCK_ROW_GAP * scale)
    ) {
        actions.chunked(NAV_DOCK_ACTIONS_PER_ROW).forEach { row ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(NAV_DOCK_ROW_GAP * scale)
            ) {
                row.forEach { action ->
                    DockActionButton(
                        action = action,
                        content = content,
                        highlight = highlight,
                        interactive = interactive,
                        shape = shape,
                        scale = scale,
                        modifier = Modifier.weight(1f)
                    )
                }
                // Keep the last row's buttons the width of a full row's.
                repeat(NAV_DOCK_ACTIONS_PER_ROW - row.size) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

/** Icon-only tile so page actions stay visually distinct from navigation rows. */
@Composable
private fun DockActionButton(
    action: NavDockAction,
    content: Color,
    highlight: Color,
    interactive: Boolean,
    shape: Shape,
    scale: Float,
    modifier: Modifier = Modifier
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val focused by interactionSource.collectIsFocusedAsState()
    val tint = if (action.highlighted) highlight else content
    val background by animateColorAsState(
        targetValue = if (focused || pressed) tint.copy(alpha = 0.12f) else Color.Transparent,
        animationSpec = MotionScheme.expressive().defaultEffectsSpec(),
        label = "dockActionBg"
    )

    Box(
        modifier = modifier
            .height(NAV_DOCK_ACTION_HEIGHT * scale)
            .clip(RoundedCornerShape(percent = 50))
            .background(background)
            .focusProperties { canFocus = false }
            .then(
                if (interactive) Modifier.clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    onClick = action.onClick
                ) else Modifier
            ),
        contentAlignment = Alignment.Center
    ) {
        // Same lower-left controller badge as the portrait top-bar actions.
        GamepadActionBadge(topAction = action.topActionBadge) {
            if (action.badgeCount > 0) {
                BadgedBox(badge = { Badge { Text(action.badgeCount.toString()) } }) {
                    Icon(
                        imageVector = action.icon,
                        contentDescription = action.contentDescription,
                        tint = tint,
                        modifier = Modifier.size(24.dp * scale)
                    )
                }
            } else {
                Icon(
                    imageVector = action.icon,
                    contentDescription = action.contentDescription,
                    tint = tint,
                    modifier = Modifier.size(24.dp * scale)
                )
            }
        }
    }
}

@Composable
private fun DockIconButton(
    icon: ImageVector,
    contentDescription: String,
    tint: Color,
    interactive: Boolean,
    scale: Float,
    shape: Shape = CircleShape,
    onClick: () -> Unit
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val focused by interactionSource.collectIsFocusedAsState()
    val layer by animateColorAsState(
        targetValue = if (focused || pressed) tint.copy(alpha = 0.12f) else Color.Transparent,
        animationSpec = MotionScheme.expressive().defaultEffectsSpec(),
        label = "dockIconButtonLayer"
    )

    Box(
        modifier = Modifier
            .size(NAV_DOCK_ICON_BUTTON_SIZE * scale)
            .clip(shape)
            .background(layer)
            .focusProperties { canFocus = false }
            .then(
                if (interactive) Modifier.clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    onClick = onClick
                ) else Modifier
            ),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(24.dp * scale)
        )
    }
}

/** Destination row without a selection fill; the travelling pill behind it draws selection. */
@Composable
private fun DockRow(
    icon: ImageVector,
    title: String,
    selected: Boolean,
    selectedContent: Color,
    content: Color,
    interactive: Boolean,
    scale: Float,
    shape: Shape? = null,
    compact: Boolean = false,
    onPressedChanged: (Boolean) -> Unit = {},
    onClick: () -> Unit
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    DisposableEffect(pressed) {
        if (pressed) {
            onPressedChanged(true)
            onDispose { onPressedChanged(false) }
        } else {
            onDispose {}
        }
    }
    // Fallback focus/press tint for pointer input when the gamepad focus ring is hidden.
    val focused by interactionSource.collectIsFocusedAsState()
    val background by animateColorAsState(
        targetValue = when {
            focused || pressed -> content.copy(alpha = 0.12f)
            else -> Color.Transparent
        },
        animationSpec = MotionScheme.expressive().defaultEffectsSpec(),
        label = "dockRowBg"
    )
    // Animate foreground tint in sync with the travelling pill so arriving labels stay readable.
    val contentColor by animateColorAsState(
        targetValue = if (selected) selectedContent else content,
        animationSpec = MotionScheme.expressive().defaultEffectsSpec(),
        label = "dockRowContent"
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height((if (compact) NAV_DOCK_ROW_HEIGHT_COMPACT else NAV_DOCK_ROW_HEIGHT) * scale)
            .background(background, RoundedCornerShape(percent = 50))
            .focusProperties { canFocus = false }
            .then(
                if (interactive) Modifier.clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    onClick = onClick
                ) else Modifier
            )
            .padding(horizontal = NAV_DOCK_ROW_PAD * scale),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp * scale)
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = contentColor,
            modifier = Modifier.size(24.dp * scale)
        )
        if (!compact) {
            Text(
                text = title,
                style = MaterialTheme.typography.labelLarge,
                color = contentColor,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f)
            )
        }
    }
}

/** Draws a 1dp seam on the dock's inner edge without adding a layout node. */
private fun Modifier.innerEdgeHairline(color: Color): Modifier = this.drawBehind {
    val line = 1.dp.toPx()
    drawRect(
        color = color,
        topLeft = Offset(0f, 0f),
        size = Size(line, size.height)
    )
}

/** Wide enough (~74dp label area) to fit "Settings" and translations beside icons without ellipsizing. */
val NAV_DOCK_WIDTH = 136.dp
val NAV_DOCK_HANDLE_WIDTH = 40.dp

val NAV_DOCK_CLEARANCE = NAV_DOCK_WIDTH + 24.dp

private val NAV_DOCK_SIDE_PAD = 12.dp
private val NAV_DOCK_VERTICAL_PAD = 8.dp
private val NAV_DOCK_ROW_GAP = 2.dp
private val NAV_DOCK_HEADER_HEIGHT = 56.dp
private val NAV_DOCK_ROW_HEIGHT = 56.dp
private val NAV_DOCK_ROW_HEIGHT_COMPACT = 48.dp
private val NAV_DOCK_ROW_PAD = 12.dp
private val NAV_DOCK_ICON_BUTTON_SIZE = 48.dp
private val NAV_DOCK_ACTION_HEIGHT = 48.dp

/** Minimal margin above the nav bar inset so the panel stays anchored to the bottom edge. */
private val NAV_DOCK_BOTTOM_PAD = 4.dp

/** Midpoint travel stretch of the selection pill, in dp. */
private const val NAV_DOCK_PILL_STRETCH = 6f

/** Max action tiles per row that fit inside [NAV_DOCK_WIDTH]. */
private const val NAV_DOCK_ACTIONS_PER_ROW = 3
