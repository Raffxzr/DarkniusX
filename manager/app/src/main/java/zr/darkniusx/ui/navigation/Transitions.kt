package zr.darkniusx.ui.navigation

import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.ui.graphics.TransformOrigin
import kotlin.math.roundToInt

const val PREF_PAGE_TRANSITION_STYLE = "page_transition_style"

enum class PageTransitionStyle(val key: String) {
    DEPTH_ZOOM("depth_zoom"),
    VERTICAL_SHEET("vertical_sheet"),
    CLASSIC_SLIDE("classic_slide");

    companion object {
        fun fromKey(raw: String?): PageTransitionStyle = when (raw?.trim()?.lowercase()) {
            VERTICAL_SHEET.key -> VERTICAL_SHEET
            CLASSIC_SLIDE.key -> CLASSIC_SLIDE
            else -> DEPTH_ZOOM
        }
    }
}

val M3EmphasizedEasing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)
const val AOSP_TRANSITION_DURATION = 350

// Equivale a sud_slide_next_in
fun aospSharedAxisEnter(): EnterTransition {
    return slideInHorizontally(
        initialOffsetX = { it / 3 },
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    ) + fadeIn(
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    )
}

// Equivale a sud_slide_next_out
fun aospSharedAxisExit(): ExitTransition {
    return slideOutHorizontally(
        targetOffsetX = { -it / 3 },
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    ) + scaleOut(
        targetScale = 0.92f,
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    )
}

// Equivale a sud_slide_back_in
fun aospSharedAxisPopEnter(): EnterTransition {
    return slideInHorizontally(
        initialOffsetX = { -it / 3 },
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    ) + fadeIn(
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    )
}

// Equivale a sud_slide_back_out
fun aospSharedAxisPopExit(): ExitTransition {
    return slideOutHorizontally(
        targetOffsetX = { it },
        animationSpec = tween(
            durationMillis = AOSP_TRANSITION_DURATION,
            easing = Easing { f -> f * f * f }
        )
    ) + scaleOut(
        targetScale = 0.85f,
        animationSpec = tween(durationMillis = AOSP_TRANSITION_DURATION, easing = M3EmphasizedEasing)
    )
}

private val EmphasizedEasing = CubicBezierEasing(0.2f, 0f, 0f, 1f)
private val EmphasizedDecelerateEasing = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)
private val EmphasizedAccelerateEasing = CubicBezierEasing(0.3f, 0f, 0.8f, 0.15f)
private val ClassicDecelerateEasing = CubicBezierEasing(0.2f, 0.85f, 0.7f, 1f)

const val TRANSITION_DURATION = 420
private const val DEPTH_ENTER_DURATION = 380
private const val DEPTH_EXIT_DURATION = 340
private const val DEPTH_POP_EXIT_DURATION = 290

fun enterTransition(style: PageTransitionStyle = PageTransitionStyle.DEPTH_ZOOM): EnterTransition = when (style) {
    PageTransitionStyle.DEPTH_ZOOM -> {
        scaleIn(
            animationSpec = tween(DEPTH_ENTER_DURATION, easing = EmphasizedDecelerateEasing),
            initialScale = 0.88f,
            transformOrigin = TransformOrigin(0.5f, 0.56f)
        ) + slideInVertically(
            animationSpec = tween(DEPTH_ENTER_DURATION, easing = EmphasizedDecelerateEasing),
            initialOffsetY = { (it * 0.06f).roundToInt() }
        ) + fadeIn(
            animationSpec = tween(200, easing = EmphasizedDecelerateEasing)
        )
    }
    PageTransitionStyle.VERTICAL_SHEET -> {
        slideInVertically(
            animationSpec = tween(DEPTH_ENTER_DURATION, easing = EmphasizedDecelerateEasing),
            initialOffsetY = { (it * 0.14f).roundToInt() }
        ) + scaleIn(
            animationSpec = tween(DEPTH_ENTER_DURATION, easing = EmphasizedDecelerateEasing),
            initialScale = 0.95f,
            transformOrigin = TransformOrigin(0.5f, 0.75f)
        ) + fadeIn(
            animationSpec = tween(200, easing = EmphasizedDecelerateEasing)
        )
    }
    PageTransitionStyle.CLASSIC_SLIDE -> {
        slideInHorizontally(
            animationSpec = tween(TRANSITION_DURATION, easing = ClassicDecelerateEasing),
            initialOffsetX = { (it * 0.5f).roundToInt() }
        ) + scaleIn(
            animationSpec = tween(TRANSITION_DURATION, easing = ClassicDecelerateEasing),
            initialScale = 0.92f,
            transformOrigin = TransformOrigin(0.5f, 0.5f)
        ) + fadeIn(
            animationSpec = tween(TRANSITION_DURATION, easing = EmphasizedAccelerateEasing)
        )
    }
}

fun exitTransition(style: PageTransitionStyle = PageTransitionStyle.DEPTH_ZOOM): ExitTransition = when (style) {
    PageTransitionStyle.DEPTH_ZOOM -> {
        scaleOut(
            animationSpec = tween(DEPTH_EXIT_DURATION, easing = EmphasizedEasing),
            targetScale = 0.92f,
            transformOrigin = TransformOrigin(0.5f, 0.48f)
        ) + fadeOut(
            animationSpec = tween(240, easing = EmphasizedEasing),
            targetAlpha = 0.82f
        )
    }
    PageTransitionStyle.VERTICAL_SHEET -> {
        scaleOut(
            animationSpec = tween(DEPTH_EXIT_DURATION, easing = EmphasizedEasing),
            targetScale = 0.94f,
            transformOrigin = TransformOrigin(0.5f, 0.45f)
        ) + fadeOut(
            animationSpec = tween(240, easing = EmphasizedEasing),
            targetAlpha = 0.85f
        )
    }
    PageTransitionStyle.CLASSIC_SLIDE -> {
        slideOutHorizontally(
            animationSpec = tween(TRANSITION_DURATION, easing = EmphasizedAccelerateEasing),
            targetOffsetX = { -(it * 0.25f).roundToInt() }
        ) + fadeOut(
            animationSpec = tween(TRANSITION_DURATION / 2, easing = EmphasizedAccelerateEasing)
        )
    }
}

fun popEnterTransition(style: PageTransitionStyle = PageTransitionStyle.DEPTH_ZOOM): EnterTransition = when (style) {
    PageTransitionStyle.DEPTH_ZOOM -> {
        scaleIn(
            animationSpec = tween(DEPTH_EXIT_DURATION, easing = EmphasizedDecelerateEasing),
            initialScale = 0.92f,
            transformOrigin = TransformOrigin(0.5f, 0.48f)
        ) + fadeIn(
            animationSpec = tween(220, easing = EmphasizedDecelerateEasing),
            initialAlpha = 0.82f
        )
    }
    PageTransitionStyle.VERTICAL_SHEET -> {
        scaleIn(
            animationSpec = tween(DEPTH_EXIT_DURATION, easing = EmphasizedDecelerateEasing),
            initialScale = 0.94f,
            transformOrigin = TransformOrigin(0.5f, 0.45f)
        ) + fadeIn(
            animationSpec = tween(220, easing = EmphasizedDecelerateEasing),
            initialAlpha = 0.85f
        )
    }
    PageTransitionStyle.CLASSIC_SLIDE -> {
        slideInHorizontally(
            animationSpec = tween(TRANSITION_DURATION, easing = ClassicDecelerateEasing),
            initialOffsetX = { -(it * 0.25f).roundToInt() }
        ) + scaleIn(
            animationSpec = tween(TRANSITION_DURATION, easing = ClassicDecelerateEasing),
            initialScale = 0.95f
        ) + fadeIn(
            animationSpec = tween(TRANSITION_DURATION / 2, easing = ClassicDecelerateEasing)
        )
    }
}

fun popExitTransition(style: PageTransitionStyle = PageTransitionStyle.DEPTH_ZOOM): ExitTransition = when (style) {
    PageTransitionStyle.DEPTH_ZOOM -> {
        scaleOut(
            animationSpec = tween(DEPTH_POP_EXIT_DURATION, easing = EmphasizedAccelerateEasing),
            targetScale = 0.90f,
            transformOrigin = TransformOrigin(0.5f, 0.56f)
        ) + slideOutVertically(
            animationSpec = tween(DEPTH_POP_EXIT_DURATION, easing = EmphasizedAccelerateEasing),
            targetOffsetY = { (it * 0.05f).roundToInt() }
        ) + fadeOut(
            animationSpec = tween(180, easing = EmphasizedAccelerateEasing)
        )
    }
    PageTransitionStyle.VERTICAL_SHEET -> {
        slideOutVertically(
            animationSpec = tween(DEPTH_POP_EXIT_DURATION, easing = EmphasizedAccelerateEasing),
            targetOffsetY = { (it * 0.14f).roundToInt() }
        ) + scaleOut(
            animationSpec = tween(DEPTH_POP_EXIT_DURATION, easing = EmphasizedAccelerateEasing),
            targetScale = 0.95f,
            transformOrigin = TransformOrigin(0.5f, 0.75f)
        ) + fadeOut(
            animationSpec = tween(180, easing = EmphasizedAccelerateEasing)
        )
    }
    PageTransitionStyle.CLASSIC_SLIDE -> {
        slideOutHorizontally(
            animationSpec = tween(TRANSITION_DURATION, easing = EmphasizedAccelerateEasing),
            targetOffsetX = { (it * 0.5f).roundToInt() }
        ) + scaleOut(
            animationSpec = tween(TRANSITION_DURATION, easing = EmphasizedAccelerateEasing),
            targetScale = 0.92f,
            transformOrigin = TransformOrigin(0.5f, 0.5f)
        ) + fadeOut(
            animationSpec = tween(TRANSITION_DURATION / 2, easing = EmphasizedAccelerateEasing)
        )
    }
}

/**
 * Shared sub-pane transition for Side Panel subscreens and Game Space settings panes.
 * Set [overlayMode] = true when the subscreen renders over an already-visible host feed.
 */
fun subPaneTransitionSpec(
    isEntering: Boolean,
    style: PageTransitionStyle = PageTransitionStyle.DEPTH_ZOOM,
    isDirectionalBack: Boolean = false,
    overlayMode: Boolean = false
): ContentTransform {
    if (isDirectionalBack) {
        val enter = slideInHorizontally(
            initialOffsetX = { -(it * 0.18f).roundToInt() },
            animationSpec = spring(dampingRatio = 0.88f, stiffness = 420f)
        ) + fadeIn(tween(180))
        val exit = slideOutHorizontally(
            targetOffsetX = { (it * 0.18f).roundToInt() },
            animationSpec = spring(dampingRatio = 0.92f, stiffness = 460f)
        ) + fadeOut(tween(140))
        return enter togetherWith exit
    }

    return when (style) {
        PageTransitionStyle.DEPTH_ZOOM -> {
            if (isEntering) {
                val enter = scaleIn(
                    initialScale = 0.91f,
                    transformOrigin = TransformOrigin(0.5f, 0.56f),
                    animationSpec = spring(dampingRatio = 0.86f, stiffness = 420f)
                ) + slideInVertically(
                    initialOffsetY = { (it * 0.05f).roundToInt() },
                    animationSpec = spring(dampingRatio = 0.88f, stiffness = 420f)
                ) + fadeIn(tween(180, easing = EmphasizedDecelerateEasing))
                val exit = if (overlayMode) {
                    ExitTransition.None
                } else {
                    scaleOut(
                        targetScale = 0.94f,
                        animationSpec = tween(220, easing = EmphasizedEasing)
                    ) + fadeOut(tween(180))
                }
                enter togetherWith exit
            } else {
                val enter = if (overlayMode) {
                    EnterTransition.None
                } else {
                    scaleIn(
                        initialScale = 0.94f,
                        animationSpec = spring(dampingRatio = 0.9f, stiffness = 440f)
                    ) + fadeIn(tween(180, easing = EmphasizedDecelerateEasing))
                }
                val exit = scaleOut(
                    targetScale = 0.91f,
                    transformOrigin = TransformOrigin(0.5f, 0.56f),
                    animationSpec = tween(200, easing = EmphasizedAccelerateEasing)
                ) + slideOutVertically(
                    targetOffsetY = { (it * 0.04f).roundToInt() },
                    animationSpec = tween(200, easing = EmphasizedAccelerateEasing)
                ) + fadeOut(tween(140, easing = EmphasizedAccelerateEasing))
                enter togetherWith exit
            }
        }
        PageTransitionStyle.VERTICAL_SHEET -> {
            if (isEntering) {
                val enter = slideInVertically(
                    initialOffsetY = { (it * 0.12f).roundToInt() },
                    animationSpec = spring(dampingRatio = 0.88f, stiffness = 400f)
                ) + fadeIn(tween(180, easing = EmphasizedDecelerateEasing))
                val exit = if (overlayMode) ExitTransition.None else fadeOut(tween(160))
                enter togetherWith exit
            } else {
                val enter = if (overlayMode) EnterTransition.None else fadeIn(tween(180))
                val exit = slideOutVertically(
                    targetOffsetY = { (it * 0.12f).roundToInt() },
                    animationSpec = tween(190, easing = EmphasizedAccelerateEasing)
                ) + fadeOut(tween(140))
                enter togetherWith exit
            }
        }
        PageTransitionStyle.CLASSIC_SLIDE -> {
            if (isEntering) {
                val enter = slideInHorizontally(
                    initialOffsetX = { (it * 0.22f).roundToInt() },
                    animationSpec = spring(dampingRatio = 0.88f, stiffness = 420f)
                ) + fadeIn(tween(180))
                val exit = if (overlayMode) {
                    ExitTransition.None
                } else {
                    slideOutHorizontally(
                        targetOffsetX = { -(it * 0.16f).roundToInt() },
                        animationSpec = spring(stiffness = Spring.StiffnessMediumLow)
                    ) + fadeOut(tween(150))
                }
                enter togetherWith exit
            } else {
                val enter = if (overlayMode) {
                    EnterTransition.None
                } else {
                    slideInHorizontally(
                        initialOffsetX = { -(it * 0.16f).roundToInt() },
                        animationSpec = spring(stiffness = Spring.StiffnessMediumLow)
                    ) + fadeIn(tween(160))
                }
                val exit = slideOutHorizontally(
                    targetOffsetX = { (it * 0.22f).roundToInt() },
                    animationSpec = spring(dampingRatio = 0.92f, stiffness = 460f)
                ) + fadeOut(tween(140))
                enter togetherWith exit
            }
        }
    }
}
