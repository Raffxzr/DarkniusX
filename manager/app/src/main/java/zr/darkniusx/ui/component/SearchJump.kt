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

package zr.darkniusx.ui.component

import android.os.SystemClock
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** A row search asked for, with the time it was asked so it can go stale. */
data class SearchJumpRequest(val entryId: String, val atUptimeMs: Long)

/**
 * Cross-route bus for search-result jumps, since search cannot hand off directly via nav arguments.
 * Only the owning screen may clear a request; other composed pager tabs must leave it untouched.
 */
object SearchJump {
    private val state = mutableStateOf<SearchJumpRequest?>(null)

    val pending: SearchJumpRequest? get() = state.value

    fun request(entryId: String) {
        state.value = SearchJumpRequest(entryId, SystemClock.uptimeMillis())
    }

    fun clear() {
        state.value = null
    }
}

private const val PULSE_MS = 1400L

private const val SETTLE_MS = 220L

private const val REQUEST_TTL_MS = 3000L

/**
 * Scrolls to a pending [SearchJump] owned by this screen and returns its entry id while pulsing.
 * Waits for the scroll to settle before pulsing so the highlight lands on the target row rather than riding the scroll.
 */
@Composable
fun LazyListState.searchJumpTarget(
    owns: (String) -> Boolean,
    indexOf: (String) -> Int?
): String? {
    val pending = SearchJump.pending
    val pulsing = remember { mutableStateOf<String?>(null) }

    LaunchedEffect(pending) {
        val req = pending ?: return@LaunchedEffect
        if (!owns(req.entryId)) return@LaunchedEffect
        if (SystemClock.uptimeMillis() - req.atUptimeMs > REQUEST_TTL_MS) {
            SearchJump.clear()
            return@LaunchedEffect
        }

        val index = indexOf(req.entryId)
        if (index != null) {
            animateScrollToItem(index)
            delay(SETTLE_MS)
        }
        pulsing.value = req.entryId
        delay(PULSE_MS)
        pulsing.value = null
        SearchJump.clear()
    }

    return pulsing.value
}

/**
 * Draws a pulse overlay when [activeId] matches [entryId], since rows paint opaque surfaces that would hide a background.
 * Pass [highlightShape] for unclipped headings; rows inside clipped card containers can leave it null.
 */
@Composable
fun JumpRow(
    activeId: String?,
    entryId: String,
    modifier: Modifier = Modifier,
    highlightShape: Shape? = null,
    content: @Composable BoxScope.() -> Unit
) {
    Box(modifier = modifier) {
        content()
        if (activeId != null && activeId == entryId) {
            val transition = rememberInfiniteTransition(label = "SearchJumpPulse")
            val alpha by transition.animateFloat(
                initialValue = 0.38f,
                targetValue = 0f,
                animationSpec = infiniteRepeatable(
                    animation = tween(durationMillis = 700, easing = LinearEasing),
                    repeatMode = RepeatMode.Reverse
                ),
                label = "SearchJumpAlpha"
            )
            if (alpha > 0.005f) {
                val shape = highlightShape ?: RoundedCornerShape(0.dp)
                Box(
                    modifier = Modifier
                        .matchParentSize()
                        .clip(shape)
                        .background(MaterialTheme.colorScheme.primary.copy(alpha = alpha))
                )
            }
        }
    }
}
