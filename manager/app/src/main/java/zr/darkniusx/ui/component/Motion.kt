/*
 * Copyright 2026 Zexshia
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package zr.darkniusx.ui.component

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.TransformOrigin

/** Mirrors Material 3's internal `MotionTokens` values, which app code cannot reference directly. */
object Motion {
    /** Entering elements: fast start, gentle settle. */
    val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)

    /** Exiting elements: slow start, quick exit. */
    val EmphasizedAccelerate = CubicBezierEasing(0.3f, 0f, 0.8f, 0.15f)

    /** Default easing for M3 state transitions. */
    val Emphasized = CubicBezierEasing(0.2f, 0f, 0f, 1f)

    /** Standard easing replacing `FastOutSlowInEasing`. */
    val Standard = CubicBezierEasing(0.4f, 0f, 0.2f, 1f)

    const val DurationShort4 = 200
    const val DurationMedium1 = 250
    const val DurationMedium2 = 300
    const val DurationMedium3 = 350

    /**
     * Keep the scrim in a separate `AnimatedVisibility` from the dialog card so
     * `cardEnterFrom`'s scale pivot resolves against card bounds, not fullscreen scrim bounds.
     */
    fun scrimEnter() = fadeIn(animationSpec = tween(DurationShort4, easing = Emphasized))

    fun scrimExit() = fadeOut(animationSpec = tween(DurationShort4, easing = Emphasized))

    /** Expands the card from [origin], normalized to card bounds ((0, 0) top-left to (1, 1) bottom-right). */
    fun cardEnterFrom(origin: Offset) = fadeIn(
        animationSpec = tween(DurationShort4, easing = EmphasizedDecelerate)
    ) + scaleIn(
        initialScale = 0.1f,
        animationSpec = tween(DurationMedium2, easing = EmphasizedDecelerate),
        transformOrigin = TransformOrigin(origin.x, origin.y)
    )

    /** Collapses the card back toward [origin] (same normalized card coordinates as [cardEnterFrom]). */
    fun cardExitTo(origin: Offset) = fadeOut(
        animationSpec = tween(DurationShort4, easing = EmphasizedAccelerate)
    ) + scaleOut(
        targetScale = 0.1f,
        animationSpec = tween(DurationShort4, easing = EmphasizedAccelerate),
        transformOrigin = TransformOrigin(origin.x, origin.y)
    )
}
