/*
 * Copyright 2026 Zexshia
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

@file:OptIn(ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.component

import android.view.KeyEvent
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.rememberSliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.round
import zr.darkniusx.ui.util.fireTapHaptic
import zr.darkniusx.ui.util.sliderTick

/**
 * Shared Material 3 slider with tap-to-seek, per-tick haptics, and D-pad stepping.
 * Deliberately omits custom track/thumb slots so M3 retains its built-in handle, gap, and press animation.
 */
@Composable
internal fun ZenithSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
    modifier: Modifier = Modifier,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    enabled: Boolean = true,
    accent: Color = MaterialTheme.colorScheme.primary,
) {
    val haptic = LocalHapticFeedback.current
    // Fire haptics on tick-index changes rather than every drag frame.
    var lastTick by remember { mutableIntStateOf(Int.MIN_VALUE) }

    val keyStep = run {
        val span = valueRange.endInclusive - valueRange.start
        if (steps > 0) span / (steps + 1) else span / 20f
    }

    Box(
        modifier = modifier.pointerInput(enabled, valueRange, steps) {
            // M3 Slider ignores plain taps below touch slop; intercept taps on the parent Box.
            // Real drags exceed tapSlop and stay owned by Slider.
            if (!enabled) return@pointerInput
            awaitEachGesture {
                // Slider consumes down events, so listen with requireUnconsumed = false on Main.
                val down = awaitFirstDown(
                    requireUnconsumed = false,
                    pass = PointerEventPass.Main
                )
                val reach = THUMB_RADIUS.toPx()
                val usable = size.width - reach * 2f
                if (usable <= 0f) return@awaitEachGesture
                val raw = valueRange.start + (down.position.x - reach) / usable *
                    (valueRange.endInclusive - valueRange.start)
                val snapped = snapToTick(raw, valueRange, steps)
                val tapSlop = TAP_SLOP.toPx()
                var dragged = false
                var pointer = down.id
                while (true) {
                    val change = awaitPointerEvent().changes.firstOrNull { it.id == pointer }
                        ?: break
                    if (!change.pressed) break
                    if ((change.position - down.position).getDistance() > tapSlop) {
                        dragged = true
                    }
                }
                if (!dragged) {
                    if (snapped != value) onValueChange(snapped)
                    onValueChangeFinished()
                    fireTapHaptic(haptic)
                }
            }
        }
    ) {
        val sliderState = rememberSliderState(
            value = value,
            steps = steps,
            trackRange = valueRange
        )
        LaunchedEffect(value) {
            if (sliderState.value != value) sliderState.value = value
        }
        Slider(
            state = sliderState,
            onValueChange = { raw ->
                sliderState.value = raw
                val tick = sliderTick(raw, valueRange, steps)
                if (tick != lastTick) {
                    lastTick = tick
                    fireTapHaptic(haptic)
                }
                onValueChange(raw)
            },
            modifier = Modifier
                .fillMaxWidth()
                .onPreviewKeyEvent { event ->
                    if (!enabled || event.type != KeyEventType.KeyDown) {
                        return@onPreviewKeyEvent false
                    }
                    when (event.nativeKeyEvent.keyCode) {
                        KeyEvent.KEYCODE_DPAD_LEFT -> {
                            val next = (value - keyStep).coerceAtLeast(valueRange.start)
                            if (next != value) {
                                onValueChange(next)
                                onValueChangeFinished()
                            }
                            true
                        }
                        KeyEvent.KEYCODE_DPAD_RIGHT -> {
                            val next = (value + keyStep).coerceAtMost(valueRange.endInclusive)
                            if (next != value) {
                                onValueChange(next)
                                onValueChangeFinished()
                            }
                            true
                        }
                        else -> false
                    }
                }
                .gamepadFocusOutline(register = true, slider = true),
            enabled = enabled,
            onValueChangeFinished = onValueChangeFinished,
            colors = SliderDefaults.colors(
                thumbColor = accent,
                activeTrackColor = accent,
                activeTickColor = accent,
                inactiveTrackColor = accent.copy(alpha = 0.24f),
            ),
        )
    }
}

/** Half the M3 slider thumb (HandleWidth 44dp); the usable track is inset by this. */
private val THUMB_RADIUS = 22.dp

/** Movement past this means the press became a drag, which the slider handles itself. */
private val TAP_SLOP = 12.dp

/** Nearest tick of the slider's own scale: `steps` dividers means `steps + 1` ticks. */
private fun snapToTick(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    steps: Int,
): Float {
    val span = range.endInclusive - range.start
    if (span <= 0f || steps <= 0) return value.coerceIn(range.start, range.endInclusive)
    val ticks = steps + 1
    val snapped = round((value - range.start) / span * ticks) / ticks
    return (range.start + snapped * span).coerceIn(range.start, range.endInclusive)
}
