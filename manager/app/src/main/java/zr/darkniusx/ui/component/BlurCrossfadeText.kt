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

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.tween
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Shared duration so a row that sizes to its text can animate in step with it. */
internal const val BlurCrossfadeDurationMillis = 600

/** Crossfades text changes through a blur so outgoing and incoming strings animate independently alongside size changes. */
@Composable
internal fun BlurCrossfadeText(
    text: String,
    modifier: Modifier = Modifier,
    color: Color = Color.Unspecified,
    style: TextStyle = LocalTextStyle.current,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
    softWrap: Boolean = true,
    blurRadius: Dp = 6.dp,
    durationMillis: Int = BlurCrossfadeDurationMillis,
    /** Change this to replay the crossfade when the text itself stays the same. */
    transitionKey: Any? = null,
) {
    // Skip blur on initial composition so text opens sharp instead of resolving from a blur.
    val isInitialComposition = remember { mutableStateOf(true) }

    AnimatedContent(
        targetState = text,
        contentKey = { if (transitionKey == null) it else transitionKey },
        transitionSpec = {
            // SizeTransform eases width/wrap changes so AnimatedContent does not snap row height or shift icons.
            fadeIn(animationSpec = tween(durationMillis)) togetherWith
                fadeOut(animationSpec = tween(durationMillis)) using
                SizeTransform(clip = false) { _, _ -> tween(durationMillis) }
        },
        label = "BlurCrossfadeText"
    ) { target ->
        // Outgoing content blurs out while incoming content sharpens from [blurRadius].
        val arriving = transition.targetState != EnterExitState.PostExit
        val blur = remember {
            Animatable(
                initialValue = if (arriving && !isInitialComposition.value) blurRadius else 0.dp,
                typeConverter = Dp.VectorConverter
            )
        }
        LaunchedEffect(arriving) {
            if (isInitialComposition.value) {
                isInitialComposition.value = false
                return@LaunchedEffect
            }
            blur.animateTo(
                targetValue = if (arriving) 0.dp else blurRadius,
                animationSpec = tween(durationMillis)
            )
        }

        Text(
            text = target,
            modifier = modifier.blur(
                radius = blur.value,
                edgeTreatment = BlurredEdgeTreatment.Unbounded
            ),
            color = color,
            style = style,
            maxLines = maxLines,
            overflow = overflow,
            softWrap = softWrap
        )
    }
}
