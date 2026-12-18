/*
 * Copyright (C) 2026-2027 Zexshia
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

package zr.darkniusx.ui.gamespace

import android.os.SystemClock
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.FloatState
import androidx.compose.runtime.mutableFloatStateOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * Shared stepped clock so ambient animations write on the same vsync instead of doubling redraws.
 * Runs only while at least one consumer retains it.
 */
internal object GameSpaceClock {
    const val TICK_MS = 33L

    val seconds = mutableFloatStateOf(0f)

    // Owned by the clock so disposing one Crossfade/AnimatedContent child cannot kill surviving consumers.
    private val clockScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var consumers = 0
    private var ticker: Job? = null

    fun retain() {
        consumers++
        if (ticker?.isActive != true) {
            val baseSeconds = seconds.floatValue
            ticker = clockScope.launch {
                val start = SystemClock.uptimeMillis()
                while (isActive) {
                    seconds.floatValue = baseSeconds + (SystemClock.uptimeMillis() - start) / 1000f
                    delay(TICK_MS)
                }
            }
        }
    }

    fun release() {
        if (--consumers <= 0) {
            ticker?.cancel()
            ticker = null
            consumers = 0
        }
    }
}

@Composable
internal fun rememberGameSpaceClock(): FloatState {
    DisposableEffect(Unit) {
        GameSpaceClock.retain()
        onDispose { GameSpaceClock.release() }
    }
    return GameSpaceClock.seconds
}
