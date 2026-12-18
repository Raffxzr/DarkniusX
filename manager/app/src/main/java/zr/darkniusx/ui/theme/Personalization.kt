package zr.darkniusx.ui.theme

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.tween
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import zr.darkniusx.R

/** Accent saturation preset applied on top of the generated dynamic palette. */
enum class AccentIntensity(val labelRes: Int) {
    Neutral(R.string.pers_accent_neutral),
    Balanced(R.string.pers_accent_balanced),
    Bright(R.string.pers_accent_bright),
    Vibrant(R.string.pers_accent_vibrant);

    /** Multiplier applied to the HSL saturation of every accent role. */
    val saturationFactor: Float
        get() = when (this) {
            Neutral -> 0.72f
            Balanced -> 1f
            Bright -> 1.28f
            Vibrant -> 1.55f
        }

    companion object {
        fun fromValue(value: Int): AccentIntensity = entries.getOrElse(value) { Balanced }
    }
}

/** App-wide corner presets; [multiplier] scales the 26dp baseline so cards land on [radiusDp]. */
enum class CornerStyle(val radiusDp: Float, val labelRes: Int) {
    Rounded(26f, R.string.pers_corner_rounded),
    Smooth(16f, R.string.pers_corner_smooth),
    Soft(12f, R.string.pers_corner_soft);

    val multiplier: Float get() = radiusDp / 26f

    companion object {
        fun fromValue(value: Int): CornerStyle = entries.getOrElse(value) { Rounded }
        fun fromMultiplier(multiplier: Float): CornerStyle =
            entries.minBy { kotlin.math.abs(it.multiplier - multiplier) }
    }
}

// Migration constants for mapping legacy float roundness prefs to the nearest CornerStyle.
private const val LEGACY_SHARP_END = 0f
private const val LEGACY_CENTER = 0.5f
private const val LEGACY_ROUND_END = 1f
private const val LEGACY_CENTER_MULTIPLIER = 1f
private const val LEGACY_SHARP_MULTIPLIER = 0.15f
private const val LEGACY_ROUND_MULTIPLIER = 2.4f

// Navbar scale caps at 1.05f to prevent tab overflow while allowing compact downscaling.
const val NAV_SCALE_MIN = 0.60f
const val NAV_SCALE_MAX = 1.05f

const val NAV_SCALE_DEFAULT = 1f

/** Tab spacing dial travel, as a multiple of the shipped gap. */
const val NAV_SPACING_MIN = 0f
const val NAV_SPACING_MAX = 2.5f

/** Maps physical [scale] travel ([NAV_SCALE_MIN]..[NAV_SCALE_MAX]) onto a 60%..150% UI readout. */
fun navScalePercent(scale: Float): Int =
    (NAV_SCALE_MIN_READOUT +
        (scale - NAV_SCALE_MIN) / (NAV_SCALE_MAX - NAV_SCALE_MIN) *
            (NAV_SCALE_MAX_READOUT - NAV_SCALE_MIN_READOUT)).roundToInt()

private const val NAV_SCALE_MIN_READOUT = 60f
private const val NAV_SCALE_MAX_READOUT = 150f

data class Personalization(
    val cornerStyle: CornerStyle = CornerStyle.Rounded,
    val textScale: Float = 1f,
    val accentIntensity: AccentIntensity = AccentIntensity.Balanced,
    val navStyle: NavStyle = NavStyle.Floating,
    val navRadius: Float = NAV_CENTER_RADIUS,
    val navLabels: NavLabelMode = NavLabelMode.SelectedOnly,
    val vibrantNav: Boolean = false,
    val navScale: Float = 1f,
    val navSpacing: Float = 1f
) {
    /** M3 shape ramp scaled by [cornerMultiplier] so Material components track card corners. */
    val shapes: Shapes
        get() {
            val m = cornerMultiplier
            return Shapes(
                extraSmall = RoundedCornerShape(4.dp * m),
                small = RoundedCornerShape(8.dp * m),
                medium = RoundedCornerShape(12.dp * m),
                large = RoundedCornerShape(16.dp * m),
                extraLarge = RoundedCornerShape(28.dp * m)
            )
        }

    /** True when the ramp is the stock one, so the theme can skip overriding it. */
    val isStockShape: Boolean
        get() = cornerStyle == CornerStyle.Rounded

    /** Corner multiplier exposed so scaled previews keep corners proportional. */
    val cornerMultiplier: Float get() = cornerStyle.multiplier

    /** Scales a card's authored [base] radius by [cornerMultiplier] (cards sit between M3 large and extraLarge). */
    fun widgetCorner(base: Dp): Shape = RoundedCornerShape(base * cornerMultiplier)

    /** Scales [base] radius while clamping to half of [height] so short surfaces stay pill-safe. */
    fun widgetCorner(base: Dp, height: Dp): Shape =
        RoundedCornerShape((base * cornerMultiplier).coerceAtMost(height / 2))

    fun bannerCorner(): Shape = widgetCorner(BANNER_CORNER_DP.dp)

    companion object {
        const val PREF_ROUNDNESS = "pers_roundness"
        const val PREF_TEXT = "pers_text_scale"
        const val PREF_ACCENT = "pers_accent_intensity"
        const val PREF_NAV_STYLE = "pers_nav_style"
        const val PREF_NAV_SHAPE = "pers_nav_shape"
        const val PREF_NAV_LABELS = "pers_nav_labels"
        const val PREF_NAV_VIBRANT = "pers_nav_vibrant"
        const val PREF_NAV_SCALE = "pers_nav_scale"
        const val PREF_NAV_SPACING = "pers_nav_spacing"

        /** Reads an ordinal preset string, or maps a legacy float slider value to the nearest preset. */
        private fun SharedPreferences.cornerStyle(): CornerStyle = when (val stored = all[PREF_ROUNDNESS]) {
            is String -> CornerStyle.fromValue(stored.toIntOrNull() ?: CornerStyle.Rounded.ordinal)
            is Float -> CornerStyle.fromMultiplier(legacyCornerMultiplier(stored))
            else -> CornerStyle.Rounded
        }

        /** Maps the old dial's position onto the multiplier curve it used to produce. */
        private fun legacyCornerMultiplier(value: Float): Float {
            val r = value.coerceIn(LEGACY_SHARP_END, LEGACY_ROUND_END)
            val t = 2f * kotlin.math.abs(r - LEGACY_CENTER)
            val extreme = if (r < LEGACY_CENTER) LEGACY_SHARP_MULTIPLIER else LEGACY_ROUND_MULTIPLIER
            return LEGACY_CENTER_MULTIPLIER + (extreme - LEGACY_CENTER_MULTIPLIER) * t
        }

        /** Reads a boolean or legacy string ("1"/"true") without triggering SharedPreferences ClassCastException. */
        private fun SharedPreferences.booleanOr(key: String, fallback: Boolean): Boolean =
            when (val stored = all[key]) {
                is Boolean -> stored
                is String -> stored == "1" || stored.equals("true", ignoreCase = true)
                else -> fallback
            }

        /** Reads a numeric pref (Float, Int, or legacy String) and falls back if non-finite or out of [range]. */
        private fun SharedPreferences.floatOr(
            key: String,
            fallback: Float,
            range: ClosedFloatingPointRange<Float> = 0f..1f
        ): Float {
            val stored = try {
                all[key]
            } catch (_: ClassCastException) {
                null
            }
            val value = when (stored) {
                is Float -> stored
                is Int -> stored.toFloat()
                is String -> stored.toFloatOrNull()
                is Boolean -> null
                else -> null
            }
            return if (value != null && value.isFinite() && value in range) value else fallback
        }

        fun read(context: Context): Personalization {
            val p = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
            return Personalization(
                cornerStyle = p.cornerStyle(),
                textScale = p.floatOr(PREF_TEXT, 1f, 0.85f..1.3f),
                accentIntensity = AccentIntensity.fromValue(
                    p.getString(PREF_ACCENT, null)?.toIntOrNull() ?: AccentIntensity.Balanced.ordinal
                ),
                // Force Floating so installs that previously saved Pinned don't restore an unshipped mode.
                navStyle = NavStyle.Floating,
                navRadius = p.floatOr(PREF_NAV_SHAPE, NAV_CENTER_RADIUS),
                navLabels = NavLabelMode.fromValue(
                    p.getString(PREF_NAV_LABELS, null)?.toIntOrNull() ?: NavLabelMode.SelectedOnly.ordinal
                ),
                vibrantNav = p.booleanOr(PREF_NAV_VIBRANT, false),
                navScale = p.floatOr(PREF_NAV_SCALE, 1f, NAV_SCALE_MIN..NAV_SCALE_MAX),
                navSpacing = p.floatOr(PREF_NAV_SPACING, 1f, NAV_SPACING_MIN..NAV_SPACING_MAX)
            )
        }
    }
}

val LocalPersonalization = staticCompositionLocalOf { Personalization() }

/** Live personalization, re-read whenever the screen writes a pref. */
@Composable
fun rememberPersonalization(): Personalization {
    val context = LocalContext.current
    val state = remember { mutableStateOf(Personalization.read(context)) }
    DisposableEffect(context) {
        val p = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, _ ->
            state.value = Personalization.read(context)
        }
        p.registerOnSharedPreferenceChangeListener(listener)
        onDispose { p.unregisterOnSharedPreferenceChangeListener(listener) }
    }
    return state.value
}
/** Mixes this color toward black or white in sRGB to avoid wide-gamut luminance clipping. */
private fun Color.push(amount: Float): Color {
    val target = if (luminance() > 0.5f) Color.Black else Color.White
    return Color(
        red = red + (target.red - red) * amount,
        green = green + (target.green - green) * amount,
        blue = blue + (target.blue - blue) * amount,
        alpha = alpha
    )
}

@Composable
@ReadOnlyComposable
fun currentPersonalization(): Personalization = LocalPersonalization.current

/** Scales an authored [base] radius by the active [Personalization.cornerMultiplier]. */
@Composable
@ReadOnlyComposable
fun azShape(base: Dp): Shape = scaledShape(base, currentPersonalization().cornerMultiplier)

/** Corner-by-corner variant for surfaces that round only one side (sheets, tabs). */
@Composable
@ReadOnlyComposable
fun azShapeCorners(
    topStart: Dp = 0.dp,
    topEnd: Dp = 0.dp,
    bottomEnd: Dp = 0.dp,
    bottomStart: Dp = 0.dp
): Shape {
    val m = currentPersonalization().cornerMultiplier
    return RoundedCornerShape(
        topStart = topStart * m,
        topEnd = topEnd * m,
        bottomEnd = bottomEnd * m,
        bottomStart = bottomStart * m
    )
}

/** Non-composable form for helpers that run outside composition (View updates, constants). */
fun scaledShape(base: Dp, multiplier: Float): Shape = RoundedCornerShape(base * multiplier)

/**
 * Scales accent role saturation in HSL to preserve hue.
 * Surface roles are excluded so high intensity does not oversaturate backgrounds.
 */
fun ColorScheme.withAccentIntensity(intensity: AccentIntensity): ColorScheme {
    if (intensity == AccentIntensity.Balanced) return this
    val f = intensity.saturationFactor
    return copy(
        primary = primary.scaledSaturation(f),
        onPrimary = onPrimary.scaledSaturation(f),
        primaryContainer = primaryContainer.scaledSaturation(f),
        onPrimaryContainer = onPrimaryContainer.scaledSaturation(f),
        secondary = secondary.scaledSaturation(f),
        onSecondary = onSecondary.scaledSaturation(f),
        secondaryContainer = secondaryContainer.scaledSaturation(f),
        tertiary = tertiary.scaledSaturation(f),
        tertiaryContainer = tertiaryContainer.scaledSaturation(f)
    )
}

private fun Color.scaledSaturation(factor: Float): Color {
    val hsl = FloatArray(3)
    colorToHSL(this, hsl)
    hsl[1] = (hsl[1] * factor).coerceIn(0f, 1f)
    return hslToColor(hsl, this.alpha)
}

private fun colorToHSL(color: Color, out: FloatArray) {
    val r = color.red
    val g = color.green
    val b = color.blue
    val max = maxOf(r, g, b)
    val min = minOf(r, g, b)
    val l = (max + min) / 2f
    out[2] = l
    if (max == min) {
        out[0] = 0f
        out[1] = 0f
        return
    }
    val d = max - min
    out[1] = if (l > 0.5f) d / (2f - max - min) else d / (max + min)
    out[0] = when (max) {
        r -> ((g - b) / d + if (g < b) 6f else 0f) / 6f
        g -> ((b - r) / d + 2f) / 6f
        else -> ((r - g) / d + 4f) / 6f
    }
}

private fun hslToColor(hsl: FloatArray, alpha: Float): Color {
    val (h, s, l) = hsl
    if (s == 0f) return Color(l, l, l, alpha)
    val q = if (l < 0.5f) l * (1f + s) else l + s - l * s
    val p = 2f * l - q
    fun channel(t: Float): Float {
        var tt = t
        if (tt < 0f) tt += 1f
        if (tt > 1f) tt -= 1f
        return when {
            tt < 1f / 6f -> p + (q - p) * 6f * tt
            tt < 1f / 2f -> q
            tt < 2f / 3f -> p + (q - p) * (2f / 3f - tt) * 6f
            else -> p
        }
    }
    return Color(channel(h + 1f / 3f), channel(h), channel(h - 1f / 3f), alpha)
}

/** Scales duration on [TweenSpec]; springs are returned untouched because their motion is physics-based. */
private fun <T> FiniteAnimationSpec<T>.stretched(factor: Float): FiniteAnimationSpec<T> =
    if (factor == 1f) this
    else when (this) {
        is TweenSpec -> tween(
            durationMillis = (durationMillis * factor).toInt(),
            delayMillis = delay,
            easing = easing
        )

        else -> this
    }


/** Navigation bar presentation; only [Floating] ships, while [Pinned] stays for the bar layout path. */
enum class NavStyle(val labelRes: Int) {
    Floating(R.string.nav_style_floating),
    Pinned(R.string.nav_style_pinned);

    companion object {
        fun fromValue(value: Int): NavStyle = entries.getOrElse(value) { Floating }
    }
}

/** Radius the banner and the cards around it are authored against, in dp. */
private const val BANNER_CORNER_DP = 26f

// Default bar corner fraction (1f = full capsule).
const val NAV_CENTER = 1f

private const val NAV_CENTER_RADIUS = NAV_CENTER

/** Unused dock edge axis; landscape uses [zr.darkniusx.ui.component.NavDock] instead. */
enum class NavEdge { Bottom, Start, End }

enum class NavLabelMode(val labelRes: Int) {
    Always(R.string.nav_label_always),
    SelectedOnly(R.string.nav_label_selected),
    Never(R.string.nav_label_never);

    companion object {
        fun fromValue(value: Int): NavLabelMode = entries.getOrElse(value) { SelectedOnly }
    }
}

/** Accent blend strength applied to blurred surfaces so neutral blurs don't turn grey. */
const val ACCENT_TINT_BLUR = 0.14f

/** Blends [amount] of primary accent into RGB while preserving alpha so translucent blur tints don't wash out. */
@Composable
fun Color.accentTint(amount: Float): Color {
    val accent = MaterialTheme.colorScheme.primary
    return Color(
        red = red + (accent.red - red) * amount,
        green = green + (accent.green - green) * amount,
        blue = blue + (accent.blue - blue) * amount,
        alpha = alpha
    )
}
