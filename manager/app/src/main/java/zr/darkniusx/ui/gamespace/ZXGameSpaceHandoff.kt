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

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.gamespace

import android.app.Activity
import android.app.ActivityOptions
import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.delay

private const val GAME_SPACE_PREFS = "settings"

const val GAME_SPACE_MODE_KEY = "game_space_mode"

private const val GAME_SPACE_LAUNCHER_ALIAS = "zr.darkniusx.ZXGameSpaceLauncher"

fun isGameSpaceLauncherEnabled(context: Context): Boolean {
    val pm = context.packageManager
    val componentName = ComponentName(context, GAME_SPACE_LAUNCHER_ALIAS)
    return when (pm.getComponentEnabledSetting(componentName)) {
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED -> true
        PackageManager.COMPONENT_ENABLED_STATE_DISABLED -> false
        PackageManager.COMPONENT_ENABLED_STATE_DEFAULT -> false
        else -> false
    }
}

fun setGameSpaceLauncherEnabled(context: Context, enabled: Boolean) {
    val pm = context.packageManager
    val componentName = ComponentName(context, GAME_SPACE_LAUNCHER_ALIAS)
    val newState = if (enabled) {
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED
    } else {
        PackageManager.COMPONENT_ENABLED_STATE_DISABLED
    }
    pm.setComponentEnabledSetting(componentName, newState, PackageManager.DONT_KILL_APP)
}

@Deprecated("Use isGameSpaceLauncherEnabled")
fun isGameSpaceEnabled(context: Context): Boolean = isGameSpaceLauncherEnabled(context)

@Deprecated("Use setGameSpaceLauncherEnabled")
fun setGameSpaceEnabled(context: Context, enabled: Boolean) {
    setGameSpaceLauncherEnabled(context, enabled)
}

// Process-scoped guard so activity recreation (rotation, reuse) does not re-launch Game Space.
private var handoffDone = false

fun isHandoffDone(): Boolean = handoffDone

fun setHandoffDone(done: Boolean) {
    handoffDone = done
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

/** Launches [ZXGameSpaceActivity] without system window transitions so the in-app fade handles the cut. */
fun launchGameSpaceSeamless(context: Context) {
    handoffDone = true
    val activity = context.findActivity()
    val intent = Intent(context, ZXGameSpaceActivity::class.java).apply {
        addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION)
        if (activity == null) {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }
    val options = ActivityOptions.makeCustomAnimation(context, 0, 0).toBundle()
    context.startActivity(intent, options)
    activity?.let { act ->
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            act.overrideActivityTransition(Activity.OVERRIDE_TRANSITION_OPEN, 0, 0)
        } else {
            @Suppress("DEPRECATION")
            act.overridePendingTransition(0, 0)
        }
    }
}

fun launchGameSpaceDirectly(activity: Activity) {
    launchGameSpaceSeamless(activity)
}

/**
 * Full-window black fade into Game Space. With [auto] it runs once per process until disarmed;
 * manual callers fire every time and reset their trigger in [onLifted].
 */
@Composable
private fun GameSpaceFade(
    armed: Boolean,
    auto: Boolean,
    onLifted: () -> Unit = {},
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val motion = MaterialTheme.motionScheme
    val fade = remember { Animatable(0f) }

    LaunchedEffect(armed) {
        if (!armed) {
            if (auto) handoffDone = false
            return@LaunchedEffect
        }
        if (auto) {
            if (handoffDone) return@LaunchedEffect
            handoffDone = true
        }
        fade.animateTo(1f, motion.defaultEffectsSpec())
        launchGameSpaceSeamless(context)
        // Hold the black cover past launch time so a slow shell start does not flash the manager behind it.
        delay(320)
        fade.animateTo(0f, motion.defaultEffectsSpec())
        onLifted()
    }

    // Apply graphicsLayer before background so alpha covers the fill drawn after it.
    Box(
        modifier = modifier
            .fillMaxSize()
            .graphicsLayer { alpha = fade.value }
            .background(Color.Black)
    )
}

/** Window-root mode handoff; turning [armed] off re-arms it for the next toggle on. */
@Composable
fun ZXGameSpaceHandoff(armed: Boolean, modifier: Modifier = Modifier) {
    GameSpaceFade(armed = armed, auto = true, modifier = modifier)
}

/** Manual entry fade; compose last in the root Box and clear the trigger state in [onLifted]. */
@Composable
fun ZXGameSpaceEntry(armed: Boolean, onLifted: () -> Unit, modifier: Modifier = Modifier) {
    GameSpaceFade(armed = armed, auto = false, onLifted = onLifted, modifier = modifier)
}
