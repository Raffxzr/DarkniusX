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

package zr.darkniusx.ui.util

import android.content.Context
import android.view.HapticFeedbackConstants
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalViewConfiguration

const val PREF_TAP_HAPTIC = "tap_haptic_feedback"

private const val PREFS = "settings"

/** Detents a continuous slider is divided into, so a drag ticks instead of buzzing every frame. */
private const val CONTINUOUS_TICKS = 100

fun isTapHapticEnabled(context: Context): Boolean =
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        .getBoolean(PREF_TAP_HAPTIC, true)

/** Shared toggle state read directly by gesture hooks so changes apply without recomposing screens. */
object TapHapticState {
    val enabled = mutableStateOf(true)

    /**
     * Set by controls that handle their own feedback so the window hook stands down.
     * Cleared on every press so a cancelled drag cannot leak into a later tap.
     */
    var suppressTap = false
    var suppressSound = false

    fun init(context: Context) {
        enabled.value = isTapHapticEnabled(context)
    }
}

fun setTapHapticEnabled(context: Context, enabled: Boolean) {
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        .edit().putBoolean(PREF_TAP_HAPTIC, enabled).apply()
    TapHapticState.enabled.value = enabled
}

/** Uses VirtualKey so the pulse respects the OS haptic setting. */
fun fireTapHaptic(haptic: HapticFeedback) {
    if (TapHapticState.enabled.value) {
        haptic.performHapticFeedback(HapticFeedbackType.VirtualKey)
    }
}

/**
 * Fires unconditionally when enabling haptics, while the toggle is still off for other hooks.
 * Falls back from the decor view to Vibrator if view haptics are suppressed.
 */
fun fireConfirmHaptic(context: Context) {
    val decorView = (context as? android.app.Activity)?.window?.decorView
    val performed = decorView?.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) == true
    if (!performed) {
        try {
            val vibrator = if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S) {
                val vm = context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? android.os.VibratorManager
                vm?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                context.getSystemService(Context.VIBRATOR_SERVICE) as? android.os.Vibrator
            }
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.Q) {
                val effect = try {
                    android.os.VibrationEffect.createPredefined(android.os.VibrationEffect.EFFECT_CLICK)
                } catch (_: Exception) {
                    android.os.VibrationEffect.createOneShot(25L, android.os.VibrationEffect.DEFAULT_AMPLITUDE)
                }
                if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) {
                    val attrs = android.os.VibrationAttributes.createForUsage(android.os.VibrationAttributes.USAGE_TOUCH)
                    vibrator?.vibrate(effect, attrs)
                } else {
                    vibrator?.vibrate(effect)
                }
            } else {
                @Suppress("DEPRECATION")
                vibrator?.vibrate(25L)
            }
        } catch (_: Exception) { }
    }
}

/**
 * Window-level tap haptic/SFX hook that reaches controls `LocalIndication` misses (e.g. `indication = null`).
 * Reads `PointerEventPass.Final` so a consumed up indicates a descendant clickable handled the tap.
 */
fun Modifier.tapHaptic(): Modifier = composed {
    val viewConfiguration = LocalViewConfiguration.current
    val haptic = LocalHapticFeedback.current
    val context = LocalContext.current

    this.pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            // Any leftover from a gesture that never produced a release is dropped here.
            TapHapticState.suppressTap = false
            TapHapticState.suppressSound = false
            val enabledAtPress = TapHapticState.enabled.value
            val longPressTimeout = viewConfiguration.longPressTimeoutMillis

            var up: PointerInputChange? = null
            var sawDownEvent = false
            while (true) {
                val change = awaitPointerEvent(PointerEventPass.Final)
                    .changes.firstOrNull { it.id == down.id } ?: break

                if (!change.pressed) {
                    up = change
                    break
                }
                // Down is already consumed by the target control; later consumption means scroll or drag.
                if (sawDownEvent && change.isConsumed) break
                if (change.uptimeMillis - down.uptimeMillis > longPressTimeout) break
                sawDownEvent = true
            }

            // Control handlers run in Main before this Final pass, so gesture suppression flags are set now.
            val released = up
            val suppressedTap = TapHapticState.suppressTap
            val suppressedSound = TapHapticState.suppressSound
            if (released != null && released.isConsumed) {
                if (enabledAtPress && !suppressedTap) {
                    haptic.performHapticFeedback(HapticFeedbackType.VirtualKey)
                }
                if (AudioUtil.isGameHubActive && !suppressedSound) {
                    AudioUtil.playOk(context)
                }
            }
        }
    }
}

/** Slot index of [value] on a slider's scale, so a drag ticks per detent and not per frame. */
internal fun sliderTick(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    steps: Int,
): Int {
    val span = range.endInclusive - range.start
    if (span <= 0f) return 0
    val divisions = if (steps > 0) steps + 1 else CONTINUOUS_TICKS
    return ((value - range.start) / span * divisions).toInt()
}
