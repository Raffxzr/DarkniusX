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

package zr.darkniusx.ui.theme

import android.content.Context
import android.graphics.RuntimeShader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.hazeBlur
import dev.chrisbanes.haze.blur.material3.Material3
import zr.darkniusx.ui.util.FixedMotion

const val PREF_EXPERIMENTAL_LIQUID_GLASS = "experimental_liquid_glass"

/** True when the opt-in Experimental Liquid Glass theme is active. */
val LocalLiquidGlassEnabled = staticCompositionLocalOf { false }

/** True when the user has disabled system animations via Developer Options / Accessibility. */
fun isReducedMotionEnabled(context: Context): Boolean =
    FixedMotion.systemDurationScale(context) <= 0.01f

/** True when the device supports Android 13+ AGSL RuntimeShader refraction highlights. */
fun supportsLiquidGlassAgsl(): Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

@Immutable
data class LiquidGlassPalette(
    val isDark: Boolean,
    val isAmoled: Boolean,
    val cardFill: Color,
    val cardElevatedFill: Color,
    val chromeFill: Color,
    val chromeBlurContainer: Color,
    val lensFill: Color,
    val lensRimTop: Color,
    val lensRimBottom: Color,
    val rimTopLeft: Color,
    val rimMid: Color,
    val rimBottomRight: Color,
    val innerSheenTop: Color,
    val accentRefraction: Color,
    val hairline: Color,
    val ambientWashPrimary: Color,
    val ambientWashTertiary: Color,
)

@Composable
fun rememberLiquidGlassPalette(): LiquidGlassPalette {
    val scheme = MaterialTheme.colorScheme
    val isAmoled = scheme.surfaceContainerLowest == Color.Black
    val isDark = isAmoled || scheme.surface.luminance() < 0.35f

    return remember(scheme, isDark, isAmoled) {
        when {
            isAmoled -> LiquidGlassPalette(
                isDark = true,
                isAmoled = true,
                cardFill = Color(0xFF14161D).copy(alpha = 0.64f),
                cardElevatedFill = Color(0xFF1A1D26).copy(alpha = 0.72f),
                chromeFill = Color(0xFF101218).copy(alpha = 0.78f),
                chromeBlurContainer = Color(0xFF0E1016).copy(alpha = 0.74f),
                lensFill = Color(0xFF1E212B).copy(alpha = 0.78f),
                lensRimTop = Color.White.copy(alpha = 0.42f),
                lensRimBottom = scheme.primary.copy(alpha = 0.28f),
                rimTopLeft = Color.White.copy(alpha = 0.28f),
                rimMid = Color.White.copy(alpha = 0.09f),
                rimBottomRight = Color.White.copy(alpha = 0.05f),
                innerSheenTop = Color.White.copy(alpha = 0.09f),
                accentRefraction = scheme.primary.copy(alpha = 0.12f),
                hairline = Color.White.copy(alpha = 0.16f),
                ambientWashPrimary = scheme.primary.copy(alpha = 0.06f),
                ambientWashTertiary = scheme.tertiary.copy(alpha = 0.05f),
            )
            isDark -> LiquidGlassPalette(
                isDark = true,
                isAmoled = false,
                cardFill = scheme.surfaceContainerHigh.copy(alpha = 0.52f),
                cardElevatedFill = scheme.surfaceContainerHighest.copy(alpha = 0.60f),
                chromeFill = scheme.surfaceContainer.copy(alpha = 0.78f),
                chromeBlurContainer = Color(0xFF1B1920).copy(alpha = 0.72f),
                lensFill = scheme.surfaceContainerHigh.copy(alpha = 0.74f),
                lensRimTop = Color.White.copy(alpha = 0.46f),
                lensRimBottom = scheme.primary.copy(alpha = 0.30f),
                rimTopLeft = Color.White.copy(alpha = 0.30f),
                rimMid = Color.White.copy(alpha = 0.11f),
                rimBottomRight = Color.White.copy(alpha = 0.06f),
                innerSheenTop = Color.White.copy(alpha = 0.11f),
                accentRefraction = scheme.primary.copy(alpha = 0.10f),
                hairline = Color.White.copy(alpha = 0.18f),
                ambientWashPrimary = scheme.primary.copy(alpha = 0.10f),
                ambientWashTertiary = scheme.tertiary.copy(alpha = 0.08f),
            )
            else -> LiquidGlassPalette(
                isDark = false,
                isAmoled = false,
                cardFill = Color.White.copy(alpha = 0.72f),
                cardElevatedFill = Color.White.copy(alpha = 0.82f),
                chromeFill = Color.White.copy(alpha = 0.80f),
                chromeBlurContainer = Color.White.copy(alpha = 0.72f),
                lensFill = Color.White.copy(alpha = 0.84f),
                lensRimTop = Color.White.copy(alpha = 0.96f),
                lensRimBottom = scheme.primary.copy(alpha = 0.24f),
                rimTopLeft = Color.White.copy(alpha = 0.92f),
                rimMid = Color.White.copy(alpha = 0.46f),
                rimBottomRight = Color.Black.copy(alpha = 0.10f),
                innerSheenTop = Color.White.copy(alpha = 0.42f),
                accentRefraction = scheme.primary.copy(alpha = 0.08f),
                hairline = Color.Black.copy(alpha = 0.10f),
                ambientWashPrimary = scheme.primary.copy(alpha = 0.10f),
                ambientWashTertiary = scheme.tertiary.copy(alpha = 0.08f),
            )
        }
    }
}

/**
 * Isolated behind @RequiresApi(33) so ART on API 29..32 never resolves RuntimeShader.
 */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private object LiquidGlassShaders {

    /**
     * Optical specular bevel + chromatic rim dispersion + press-bloom sheen.
     * Supports per-corner radii uCornerRadii = (topEnd, bottomEnd, topStart, bottomStart),
     * including sharp 0px and asymmetric corners. All smoothstep edges strictly satisfy edge0 < edge1.
     */
    private const val LIQUID_GLASS_RIM_AGSL = """
        uniform float2 uResolution;
        uniform float4 uCornerRadii;
        uniform float uPressProgress;
        uniform float uIsDark;
        uniform float4 uAccentTint;

        float sdRoundedBox4(float2 p, float2 b, float4 r) {
            float2 rPair = (p.x > 0.0) ? r.xy : r.zw;
            float cr = (p.y > 0.0) ? rPair.y : rPair.x;
            cr = clamp(cr, 0.0, min(b.x, b.y));
            float2 q = abs(p) - b + float2(cr);
            return length(max(q, float2(0.0))) + min(max(q.x, q.y), 0.0) - cr;
        }

        half4 main(float2 fragCoord) {
            float2 halfSize = max(uResolution * 0.5, float2(1.0));
            float2 p = fragCoord - halfSize;
            float d = sdRoundedBox4(p, halfSize, uCornerRadii);
            if (d > 1.0) {
                return half4(0.0);
            }

            float2 n = p / halfSize;
            float topLeft = clamp(0.68 - 0.56 * n.y - 0.34 * n.x, 0.0, 1.0);
            float bottomBounce = clamp(0.32 * n.y + 0.24 * n.x, 0.0, 1.0);

            float rimR = smoothstep(-3.2, -0.35, d - 0.45) * (1.0 - smoothstep(-0.35, 0.65, d - 0.45));
            float rimG = smoothstep(-3.0, -0.30, d) * (1.0 - smoothstep(-0.35, 0.65, d));
            float rimB = smoothstep(-3.2, -0.35, d + 0.45) * (1.0 - smoothstep(-0.35, 0.65, d + 0.45));

            float rimWeight = (0.35 + 0.65 * topLeft + 0.25 * bottomBounce);
            float rimIntensity = mix(0.62, 0.34, uIsDark) * rimWeight;

            float topSheen = (1.0 - smoothstep(-0.95, 0.05, n.y)) * smoothstep(-1.0, 0.0, d) * mix(0.24, 0.09, uIsDark);

            float radial = 1.0 - clamp(length(n * float2(0.75, 1.05)), 0.0, 1.0);
            float pressBloom = uPressProgress * radial * mix(0.22, 0.14, uIsDark);

            float3 rimRgb = float3(rimR, rimG, rimB) * rimIntensity;
            float3 sheenRgb = float3(1.0) * (topSheen + pressBloom);
            float3 accentRgb = uAccentTint.rgb * (rimG * 0.22 + pressBloom * 0.38);

            float alpha = clamp(max(max(rimR, rimG), rimB) * rimIntensity + topSheen + pressBloom, 0.0, 0.92);
            float3 premulRgb = clamp(rimRgb + sheenRgb + accentRgb, 0.0, alpha);
            return half4(half3(premulRgb), half(alpha));
        }
    """

    /**
     * Convex sliding crystal lens shader for BottomNavBar and NavDock active pill.
     * All smoothstep edges strictly satisfy edge0 < edge1, returning single-premultiplied RGBA.
     */
    private const val LIQUID_LENS_AGSL = """
        uniform float2 uResolution;
        uniform float uCornerRadius;
        uniform float uStretch;
        uniform float uBloom;
        uniform float uIsDark;
        uniform float4 uAccentTint;

        float sdRoundedBox(float2 p, float2 b, float r) {
            float cr = clamp(r, 0.0, min(b.x, b.y));
            float2 q = abs(p) - b + float2(cr);
            return length(max(q, float2(0.0))) + min(max(q.x, q.y), 0.0) - cr;
        }

        half4 main(float2 fragCoord) {
            float2 halfSize = max(uResolution * 0.5, float2(1.0));
            float2 p = fragCoord - halfSize;
            float d = sdRoundedBox(p, halfSize, uCornerRadius);
            if (d > 1.0) {
                return half4(0.0);
            }

            float2 n = p / halfSize;
            float topSpecular = (1.0 - smoothstep(-0.95, 0.15, n.y)) * (1.0 - 0.35 * abs(n.x));
            float rimOuter = smoothstep(-3.6, -0.35, d) * (1.0 - smoothstep(-0.35, 0.65, d));
            float dispersion = 0.65 + uStretch * 0.85;
            float rimR = smoothstep(-3.6, -0.35, d - dispersion) * (1.0 - smoothstep(-0.35, 0.65, d - dispersion));
            float rimB = smoothstep(-3.6, -0.35, d + dispersion) * (1.0 - smoothstep(-0.35, 0.65, d + dispersion));

            float rimStrength = mix(0.75, 0.44, uIsDark) * (0.55 + 0.45 * topSpecular + 0.25 * uStretch);
            float coreGlow = (1.0 - clamp(length(n * float2(0.8, 1.0)), 0.0, 1.0)) * (0.08 + uBloom * 0.16);
            float dome = topSpecular * mix(0.32, 0.16, uIsDark);

            float3 rgb = float3(rimR, rimOuter, rimB) * rimStrength
                + float3(1.0) * (dome + coreGlow)
                + uAccentTint.rgb * (0.12 + uStretch * 0.16 + uBloom * 0.18);

            float alpha = clamp(max(rimOuter * rimStrength, dome + coreGlow), 0.0, 0.90);
            float3 premulRgb = clamp(rgb, 0.0, alpha);
            return half4(half3(premulRgb), half(alpha));
        }
    """

    class Holder(val shader: RuntimeShader, val brush: ShaderBrush)

    fun newRimHolder(): Any? = runCatching {
        val shader = RuntimeShader(LIQUID_GLASS_RIM_AGSL)
        Holder(shader, ShaderBrush(shader))
    }.getOrNull()

    fun newLensHolder(): Any? = runCatching {
        val shader = RuntimeShader(LIQUID_LENS_AGSL)
        Holder(shader, ShaderBrush(shader))
    }.getOrNull()

    fun configureRimBrush(
        holder: Any?,
        widthPx: Float,
        heightPx: Float,
        topStartRadiusPx: Float,
        topEndRadiusPx: Float,
        bottomEndRadiusPx: Float,
        bottomStartRadiusPx: Float,
        pressProgress: Float,
        isDark: Boolean,
        accentTint: Color,
    ): ShaderBrush? {
        val h = holder as? Holder ?: return null
        return runCatching {
            h.shader.setFloatUniform("uResolution", widthPx.coerceAtLeast(1f), heightPx.coerceAtLeast(1f))
            h.shader.setFloatUniform(
                "uCornerRadii",
                topEndRadiusPx.coerceAtLeast(0f),
                bottomEndRadiusPx.coerceAtLeast(0f),
                topStartRadiusPx.coerceAtLeast(0f),
                bottomStartRadiusPx.coerceAtLeast(0f)
            )
            h.shader.setFloatUniform("uPressProgress", pressProgress.coerceIn(0f, 1f))
            h.shader.setFloatUniform("uIsDark", if (isDark) 1f else 0f)
            h.shader.setFloatUniform("uAccentTint", accentTint.red, accentTint.green, accentTint.blue, accentTint.alpha)
            h.brush
        }.getOrNull()
    }

    fun configureLensBrush(
        holder: Any?,
        widthPx: Float,
        heightPx: Float,
        cornerRadiusPx: Float,
        stretch: Float,
        bloom: Float,
        isDark: Boolean,
        accentTint: Color,
    ): ShaderBrush? {
        val h = holder as? Holder ?: return null
        return runCatching {
            h.shader.setFloatUniform("uResolution", widthPx.coerceAtLeast(1f), heightPx.coerceAtLeast(1f))
            h.shader.setFloatUniform("uCornerRadius", cornerRadiusPx.coerceAtLeast(0f))
            h.shader.setFloatUniform("uStretch", stretch.coerceIn(0f, 1f))
            h.shader.setFloatUniform("uBloom", bloom.coerceIn(0f, 1f))
            h.shader.setFloatUniform("uIsDark", if (isDark) 1f else 0f)
            h.shader.setFloatUniform("uAccentTint", accentTint.red, accentTint.green, accentTint.blue, accentTint.alpha)
            h.brush
        }.getOrNull()
    }
}

/**
 * Spring press-bloom state (0f at rest -> 1f when pressed), honoring reduced motion.
 */
@Composable
fun rememberLiquidPressBloom(
    interactionSource: InteractionSource,
    enabled: Boolean = true,
): State<Float> {
    val context = LocalContext.current
    val reducedMotion = remember(context) { isReducedMotionEnabled(context) }
    val pressed by interactionSource.collectIsPressedAsState()
    return animateFloatAsState(
        targetValue = if (enabled && pressed) 1f else 0f,
        animationSpec = if (reducedMotion) {
            snap()
        } else {
            spring(
                dampingRatio = Spring.DampingRatioMediumBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        },
        label = "liquidPressBloom"
    )
}

/** Subtle crystal bloom scale on press without triggering layout passes. */
@Composable
fun Modifier.liquidGlassPressScale(
    pressProgress: Float,
    maxScale: Float = 1.016f,
): Modifier {
    val context = LocalContext.current
    val reducedMotion = remember(context) { isReducedMotionEnabled(context) }
    if (reducedMotion || pressProgress <= 0.001f) return this
    val s = 1f + (maxScale - 1f) * pressProgress.coerceIn(0f, 1f)
    return this.graphicsLayer {
        scaleX = s
        scaleY = s
    }
}

/**
 * Lightweight translucent crystal surface with AGSL specular bevel (API 33+) or gradient rim (API 29..32).
 * Intended for scrollable list containers, Home cards, and Tweaks tiles so scrolling stays 60/120fps smooth.
 */
@Composable
fun Modifier.liquidGlassCard(
    shape: Shape,
    cornerRadiusDp: Dp = 24.dp,
    elevated: Boolean = false,
    pressProgress: Float = 0f,
    topStartRadiusDp: Dp = cornerRadiusDp,
    topEndRadiusDp: Dp = cornerRadiusDp,
    bottomEndRadiusDp: Dp = cornerRadiusDp,
    bottomStartRadiusDp: Dp = cornerRadiusDp,
): Modifier {
    val palette = rememberLiquidGlassPalette()
    val baseFill = if (elevated) palette.cardElevatedFill else palette.cardFill
    val accent = MaterialTheme.colorScheme.primary
    val rimHolder = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LiquidGlassShaders.newRimHolder()
        } else {
            null
        }
    }
    val rimBrush = remember(palette) {
        Brush.linearGradient(
            colors = listOf(palette.rimTopLeft, palette.rimMid, palette.rimBottomRight)
        )
    }

    return this
        .clip(shape)
        .background(baseFill, shape)
        .drawWithCache {
            val tlPx = topStartRadiusDp.toPx().coerceAtLeast(0f)
            val trPx = topEndRadiusDp.toPx().coerceAtLeast(0f)
            val brPx = bottomEndRadiusDp.toPx().coerceAtLeast(0f)
            val blPx = bottomStartRadiusDp.toPx().coerceAtLeast(0f)
            val fallbackTopSheen = Brush.verticalGradient(
                0f to palette.innerSheenTop.copy(
                    alpha = (palette.innerSheenTop.alpha + pressProgress * 0.10f).coerceAtMost(0.55f)
                ),
                0.42f to Color.Transparent,
                startY = 0f,
                endY = size.height
            )
            onDrawWithContent {
                drawContent()
                val agslBrush = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    LiquidGlassShaders.configureRimBrush(
                        holder = rimHolder,
                        widthPx = size.width,
                        heightPx = size.height,
                        topStartRadiusPx = tlPx,
                        topEndRadiusPx = trPx,
                        bottomEndRadiusPx = brPx,
                        bottomStartRadiusPx = blPx,
                        pressProgress = pressProgress,
                        isDark = palette.isDark,
                        accentTint = accent
                    )
                } else {
                    null
                }
                if (agslBrush != null) {
                    drawRect(brush = agslBrush)
                } else {
                    drawRect(brush = fallbackTopSheen)
                }
            }
        }
        .border(width = 1.dp, brush = rimBrush, shape = shape)
}

/**
 * Full optical Liquid Glass floating chrome: live Haze 2 backdrop blur + translucent crystal wash +
 * AGSL specular refraction rim (API 33+) or frosted gradient bevel (API 29..32).
 * Intended for BottomNavBar, NavDock, AZenithSheet, AZenithDialog, and interactive previews.
 */
@Composable
fun Modifier.liquidGlassChrome(
    shape: Shape,
    cornerRadiusDp: Dp = 28.dp,
    hazeState: HazeState? = null,
    useBackdropInput: Boolean = false,
    blurRadius: Dp = 26.dp,
    elevated: Boolean = false,
    pressProgress: Float = 0f,
    topStartRadiusDp: Dp = cornerRadiusDp,
    topEndRadiusDp: Dp = cornerRadiusDp,
    bottomEndRadiusDp: Dp = cornerRadiusDp,
    bottomStartRadiusDp: Dp = cornerRadiusDp,
): Modifier {
    val palette = rememberLiquidGlassPalette()
    val accent = MaterialTheme.colorScheme.primary
    val rimHolder = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LiquidGlassShaders.newRimHolder()
        } else {
            null
        }
    }
    val rimBrush = remember(palette) {
        Brush.linearGradient(
            colors = listOf(palette.rimTopLeft, palette.rimMid, palette.rimBottomRight)
        )
    }

    val blurMod = if (hazeState != null) {
        val input = if (useBackdropInput) HazeInput.Backdrop(hazeState) else HazeInput.Sources(hazeState)
        Modifier.hazeBlur(
            input = input,
            style = HazeBlurStyle.Material3(
                containerColor = palette.chromeBlurContainer
            ) { blurRadius(blurRadius) }
        )
    } else {
        Modifier.background(if (elevated) palette.cardElevatedFill else palette.chromeFill, shape)
    }

    return this
        .clip(shape)
        .then(blurMod)
        .drawWithCache {
            val tlPx = topStartRadiusDp.toPx().coerceAtLeast(0f)
            val trPx = topEndRadiusDp.toPx().coerceAtLeast(0f)
            val brPx = bottomEndRadiusDp.toPx().coerceAtLeast(0f)
            val blPx = bottomStartRadiusDp.toPx().coerceAtLeast(0f)
            val fallbackSheen = Brush.verticalGradient(
                0f to palette.innerSheenTop.copy(
                    alpha = (palette.innerSheenTop.alpha + 0.06f + pressProgress * 0.12f).coerceAtMost(0.65f)
                ),
                0.48f to palette.accentRefraction.copy(alpha = palette.accentRefraction.alpha * 0.6f),
                1f to Color.Transparent,
                startY = 0f,
                endY = size.height
            )
            onDrawWithContent {
                drawContent()
                val agslBrush = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    LiquidGlassShaders.configureRimBrush(
                        holder = rimHolder,
                        widthPx = size.width,
                        heightPx = size.height,
                        topStartRadiusPx = tlPx,
                        topEndRadiusPx = trPx,
                        bottomEndRadiusPx = brPx,
                        bottomStartRadiusPx = blPx,
                        pressProgress = pressProgress,
                        isDark = palette.isDark,
                        accentTint = accent
                    )
                } else {
                    null
                }
                if (agslBrush != null) {
                    drawRect(brush = agslBrush)
                } else {
                    drawRect(brush = fallbackSheen)
                }
            }
        }
        .border(width = 1.dp, brush = rimBrush, shape = shape)
}

/**
 * Convex crystal navigation lens for the sliding active indicator in BottomNavBar and NavDock.
 */
@Composable
fun Modifier.liquidGlassLens(
    shape: Shape,
    cornerRadiusDp: Dp = 24.dp,
    stretch: Float = 0f,
    bloom: Float = 0f,
): Modifier {
    val palette = rememberLiquidGlassPalette()
    val accent = MaterialTheme.colorScheme.primary
    val lensHolder = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LiquidGlassShaders.newLensHolder()
        } else {
            null
        }
    }
    val lensRimBrush = remember(palette) {
        Brush.linearGradient(
            colors = listOf(palette.lensRimTop, palette.rimMid, palette.lensRimBottom)
        )
    }

    return this
        .clip(shape)
        .background(palette.lensFill, shape)
        .drawWithCache {
            val radiusPx = cornerRadiusDp.toPx().coerceAtLeast(0f)
            val fallbackLensSheen = Brush.verticalGradient(
                0f to palette.lensRimTop.copy(alpha = if (palette.isDark) 0.24f else 0.50f),
                0.55f to accent.copy(alpha = (0.06f + stretch * 0.08f + bloom * 0.08f)),
                1f to Color.Transparent,
                startY = 0f,
                endY = size.height
            )
            onDrawWithContent {
                drawContent()
                val agslBrush = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    LiquidGlassShaders.configureLensBrush(
                        holder = lensHolder,
                        widthPx = size.width,
                        heightPx = size.height,
                        cornerRadiusPx = radiusPx,
                        stretch = stretch,
                        bloom = bloom,
                        isDark = palette.isDark,
                        accentTint = accent
                    )
                } else {
                    null
                }
                if (agslBrush != null) {
                    drawRoundRect(
                        brush = agslBrush,
                        cornerRadius = CornerRadius(radiusPx, radiusPx)
                    )
                } else {
                    drawRect(brush = fallbackLensSheen)
                }
            }
        }
        .border(width = 1.dp, brush = lensRimBrush, shape = shape)
}

/**
 * Calm, theme-derived tonal ambient wash behind screen content when Liquid Glass is active.
 * Gives floating Haze 2 chrome and translucent cards subtle depth to refract without noisy blobs.
 */
@Composable
fun Modifier.liquidGlassAmbientBackdrop(): Modifier {
    val palette = rememberLiquidGlassPalette()
    val base = MaterialTheme.colorScheme.background
    return this.drawWithCache {
        val w = size.width.coerceAtLeast(1f)
        val h = size.height.coerceAtLeast(1f)
        val primaryWash = Brush.radialGradient(
            colors = listOf(palette.ambientWashPrimary, Color.Transparent),
            center = Offset(w * 0.16f, h * 0.10f),
            radius = maxOf(w, h) * 0.72f
        )
        val tertiaryWash = Brush.radialGradient(
            colors = listOf(palette.ambientWashTertiary, Color.Transparent),
            center = Offset(w * 0.88f, h * 0.84f),
            radius = maxOf(w, h) * 0.68f
        )
        onDrawBehind {
            drawRect(color = base, size = Size(size.width, size.height))
            drawRect(brush = primaryWash, size = Size(size.width, size.height))
            drawRect(brush = tertiaryWash, size = Size(size.width, size.height))
        }
    }
}
