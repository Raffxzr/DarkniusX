/*
 * Copyright (C) 2026-2027 Rianixia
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

import androidx.annotation.OptIn
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateDp
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.theme.scaledShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import dev.chrisbanes.haze.HazeState
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import android.content.Context
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.draw.blur
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.lifecycle.compose.currentStateAsState


@Composable
fun ScreenWrapper(
    navController: androidx.navigation.NavController,
    
    modifier: Modifier = Modifier,
    animatedVisibilityScope: AnimatedVisibilityScope? = null,
    content: @Composable () -> Unit
) {
    val lifecycleOwner = LocalLifecycleOwner.current
    val shapeMultiplier = currentPersonalization().cornerMultiplier
    
    val initialCurrentState = lifecycleOwner.lifecycle.currentStateAsState().value
    var isResumed by remember { mutableStateOf(initialCurrentState.isAtLeast(Lifecycle.State.RESUMED)) }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                isResumed = true
            } else if (event == Lifecycle.Event.ON_PAUSE) {
                isResumed = false
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    // Subscribe to back-stack flows so Compose re-reads the synchronous navController properties below on changes.
    val visibleEntriesState by navController.visibleEntries.collectAsState()
    val currentBackStackEntryState by navController.currentBackStackEntryAsState()

    val syncVisibleEntries = navController.visibleEntries.collectAsState().value.also { _ -> visibleEntriesState }

    val myEntry = lifecycleOwner as? androidx.navigation.NavBackStackEntry
    val myRoute = myEntry?.destination?.route
    val isMainRootScreen = myRoute == "main" || myRoute == "get_started"
    val hasVisibleNonMainRootScreen = syncVisibleEntries.any { entry ->
        entry.destination.route?.let { route -> (route != "main" && route != "get_started") } == true
    }
    
    val context = LocalContext.current
    val reducedMotion = zr.darkniusx.ui.util.FixedMotion.systemDurationScale(context) <= 0f
    val transition = animatedVisibilityScope?.transition
    val isTransitionFinished = transition?.currentState == EnterExitState.Visible && transition.targetState == EnterExitState.Visible
    val shouldRunDepthEffects = !reducedMotion && (!isMainRootScreen || (hasVisibleNonMainRootScreen && !isTransitionFinished))

    // Use previousBackStackEntry rather than visibleEntries: predictive back composes it without re-emitting visibleEntries.
    // Touching currentBackStackEntryState forces Compose to re-read previousBackStackEntry on navigate/pop commits.
    val previousEntryId = navController.previousBackStackEntry?.id.also { _ -> currentBackStackEntryState }
    val shouldDim = myEntry != null && previousEntryId == myEntry.id

    val settingsPrefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    val disableBlurAllOver = !settingsPrefs.getBoolean("expressive_blur_ui", false)

    // Container morph: entering and receding screens round to 28dp while in flight and settle cleanly at 0dp.
    val containerMorphEasing = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)
    val targetRadius = if (shouldRunDepthEffects && !isResumed) 28f else 0f
    val animatedCornerRadius = if (transition != null) {
        val animatedValue by transition.animateFloat(
            transitionSpec = { tween(durationMillis = 340, easing = containerMorphEasing) },
            label = "cornerRadius"
        ) { state ->
            if (shouldRunDepthEffects && (state == EnterExitState.PostExit || state == EnterExitState.PreEnter)) {
                28f
            } else {
                0f
            }
        }
        animatedValue
    } else {
        val fallbackCornerRadius = remember { Animatable(targetRadius) }
        LaunchedEffect(targetRadius) {
            fallbackCornerRadius.animateTo(targetRadius, animationSpec = tween(durationMillis = 340, easing = containerMorphEasing))
        }
        fallbackCornerRadius.value
    }

    val targetDim = if (shouldRunDepthEffects && shouldDim) {
        if (disableBlurAllOver) 0.75f else 0.4f
    } else {
        0f
    }
    val animatedDimAlpha = if (transition != null) {
        val animatedValue by transition.animateFloat(
            transitionSpec = { tween(durationMillis = 350, easing = CubicBezierEasing(0.5f, 0f, 0.8f, 0.2f)) },
            label = "dimAlpha"
        ) { state ->
            if (shouldRunDepthEffects && shouldDim && (state == EnterExitState.PostExit || state == EnterExitState.PreEnter)) {
                if (disableBlurAllOver) 0.75f else 0.4f
            } else {
                0f
            }
        }
        animatedValue
    } else {
        val fallbackDimAlpha = remember { Animatable(targetDim) }
        LaunchedEffect(targetDim) {
            fallbackDimAlpha.animateTo(targetDim, animationSpec = tween(durationMillis = 350, easing = FastOutSlowInEasing))
        }
        fallbackDimAlpha.value
    }

    val targetBlur = if (shouldRunDepthEffects && shouldDim && !disableBlurAllOver) 24f else 0f
    val animatedBlurRadius = if (transition != null) {
        val animatedValue by transition.animateDp(
            transitionSpec = { tween(durationMillis = 350, easing = CubicBezierEasing(0.5f, 0f, 0.8f, 0.2f)) },
            label = "blurRadius"
        ) { state ->
            if (shouldRunDepthEffects && shouldDim && !disableBlurAllOver && (state == EnterExitState.PostExit || state == EnterExitState.PreEnter)) {
                24.dp
            } else {
                0.dp
            }
        }
        animatedValue
    } else {
        val fallbackBlurRadius = remember { Animatable(targetBlur) }
        LaunchedEffect(targetBlur) {
            fallbackBlurRadius.animateTo(targetBlur, animationSpec = tween(durationMillis = 350, easing = FastOutSlowInEasing))
        }
        fallbackBlurRadius.value.dp
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            // Keep compositingStrategy offscreen throughout depth transitions to prevent a RenderNode flash when clipping starts.
            // Root tab switches stay on Auto when no deeper screen is visible to avoid the offscreen layer cost.
            .graphicsLayer {
                compositingStrategy = if (shouldRunDepthEffects) {
                    CompositingStrategy.Offscreen
                } else {
                    CompositingStrategy.Auto
                }
                if (shouldRunDepthEffects && animatedCornerRadius > 0.5f) {
                    this.shape = scaledShape(animatedCornerRadius.dp, shapeMultiplier)
                    this.clip = true
                } else {
                    this.clip = false
                }
            }
            .blur(radius = if (shouldRunDepthEffects) animatedBlurRadius else 0.dp)
            .background(MaterialTheme.colorScheme.background)
    ) {
        val rootHazeState = LocalAppHazeState.current
        val subscreenHazeState = remember { HazeState() }
        val horizontalSafeInsets = WindowInsets.systemBars
            .union(WindowInsets.displayCutout)
            .only(WindowInsetsSides.Horizontal)
        CompositionLocalProvider(
            LocalAppHazeState provides if (isMainRootScreen) (rootHazeState ?: subscreenHazeState) else subscreenHazeState
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .then(
                        if (!isMainRootScreen) {
                            Modifier.windowInsetsPadding(horizontalSafeInsets)
                        } else {
                            Modifier
                        }
                    )
            ) {
                content()
            }
        }

        val amoled = MaterialTheme.colorScheme.surfaceContainerLowest == Color.Black
        val dimColor = if (amoled) Color.Black else MaterialTheme.colorScheme.scrim
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { alpha = if (shouldRunDepthEffects) animatedDimAlpha else 0f }
                .background(dimColor)
        )
    }
}
