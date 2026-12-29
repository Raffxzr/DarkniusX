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

import androidx.compose.animation.core.LinearEasing
import androidx.compose.foundation.background
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeProgressive
import dev.chrisbanes.haze.hazeSource
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.hazeBlur
import zr.darkniusx.ui.theme.LocalLiquidGlassEnabled
import zr.darkniusx.ui.theme.liquidGlassAmbientBackdrop
import zr.darkniusx.ui.theme.rememberLiquidGlassPalette

/** Mirrors the `expressive_blur_ui` pref; provided once at the app root. */
val LocalAppBlurEnabled = compositionLocalOf { false }

/**
 * Transparent when blur is on so the app-bar fade reveals content behind it.
 * Pair with [ScaffoldContentColor]: contentColorFor(Color.Transparent) falls back to Color.Black.
 */
@Composable
fun ScaffoldContainerColor(surface: Color): Color =
    if (LocalAppBlurEnabled.current) Color.Transparent else surface

/** Content colour to pair with [ScaffoldContainerColor]; never falls back to black. */
@Composable
fun ScaffoldContentColor(): Color = MaterialTheme.colorScheme.onSurface

/** Apply to the scrolling list, not the screen root, or the app bar will sample itself. */
@Composable
fun Modifier.hazePageSource(
    backgroundColor: Color = MaterialTheme.colorScheme.surface
): Modifier {
    val hazeState = LocalAppHazeState.current
    val isLiquidGlass = LocalLiquidGlassEnabled.current
    val usesDefaultSurface = backgroundColor == MaterialTheme.colorScheme.surface
    return when {
        LocalAppBlurEnabled.current && hazeState != null -> {
            if (isLiquidGlass && usesDefaultSurface) {
                this
                    .hazeSource(hazeState)
                    .liquidGlassAmbientBackdrop()
            } else {
                this
                    .hazeSource(hazeState)
                    .background(backgroundColor)
            }
        }
        isLiquidGlass && usesDefaultSurface -> this.liquidGlassAmbientBackdrop()
        else -> this
    }
}

/**
 * Progressive blur plus a low-alpha surface tint on the app bar node (blur alone looks flat on light surfaces).
 * Skips blur when [overlap] <= 0 to avoid sampling empty background, falling back to an opaque gradient.
 */
@Composable
fun Modifier.appBarFade(surface: Color, overlap: Float): Modifier {
    val hazeState = LocalAppHazeState.current
    val isLiquidGlass = LocalLiquidGlassEnabled.current
    val glassPalette = rememberLiquidGlassPalette()

    if (isLiquidGlass) {
        if (overlap <= 0f) {
            return this
        }
        val clampedOverlap = overlap.coerceIn(0f, 1f)
        val glassBlurStyle = HazeBlurStyle {
            backgroundColor(surface)
            blurRadius(34.dp)
            progressive(
                HazeProgressive.verticalGradient(
                    easing = LinearEasing,
                    startIntensity = 1f,
                    endIntensity = 0.2f,
                )
            )
        }
        val wash = glassPalette.chromeBlurContainer
        val hairline = glassPalette.hairline.copy(alpha = glassPalette.hairline.alpha * clampedOverlap)
        return this
            .then(
                if (hazeState != null) {
                    Modifier.hazeBlur(input = HazeInput.Sources(hazeState), style = glassBlurStyle)
                } else {
                    Modifier
                }
            )
            .background(
                Brush.verticalGradient(
                    0f to wash.copy(alpha = (wash.alpha + 0.14f).coerceAtMost(0.75f) * clampedOverlap),
                    0.55f to wash.copy(alpha = wash.alpha * 0.72f * clampedOverlap),
                    1f to Color.Transparent,
                )
            )
            .drawBehind {
                val strokePx = 1.dp.toPx()
                drawRect(
                    color = hairline,
                    topLeft = Offset(0f, size.height - strokePx),
                    size = Size(size.width, strokePx)
                )
            }
    }

    if (!LocalAppBlurEnabled.current || hazeState == null || overlap <= 0f) {
        return background(
            Brush.verticalGradient(
                0f to surface,
                0.4f to surface.copy(alpha = 0.9f),
                0.5f to surface.copy(alpha = 0.8f),
                0.6f to surface.copy(alpha = 0.7f),
                0.7f to surface.copy(alpha = 0.5f),
                0.8f to surface.copy(alpha = 0.4f),
                0.9f to surface.copy(alpha = 0.3f),
                1f to Color.Transparent,
            )
        )
    }

    val style = HazeBlurStyle {
        backgroundColor(surface)
        // progressive() only rescales an existing blur, so blurRadius must be set.
        blurRadius(32.dp)
        // Leave startY/endY at default (Infinity px) so the ramp spans the full node.
        progressive(
            HazeProgressive.verticalGradient(
                easing = LinearEasing,
                startIntensity = 1f,
                endIntensity = 0f,
            )
        )
    }

    // Apply hazeBlur before the gradient tint so the tint layers over the blur, under bar content.
    return this
        .hazeBlur(input = HazeInput.Sources(hazeState), style = style)
        .background(
            Brush.verticalGradient(
                0f to surface.copy(alpha = 0.55f * overlap),
                0.45f to surface.copy(alpha = 0.35f * overlap),
                0.75f to surface.copy(alpha = 0.12f * overlap),
                1f to Color.Transparent,
            )
        )
}