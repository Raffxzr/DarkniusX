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

import zr.darkniusx.ui.sidepanel.ZXSidePanelService

import android.content.Context
import android.content.SharedPreferences
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.InputDevice
import android.view.MotionEvent
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import dev.chrisbanes.haze.HazeState
import zr.darkniusx.ui.component.GamepadDirectionRepeat
import zr.darkniusx.ui.component.GamepadInput
import zr.darkniusx.ui.component.GamepadStickScroll
import zr.darkniusx.ui.component.LocalActiveDialogCount
import zr.darkniusx.ui.component.LocalAppBlurEnabled
import zr.darkniusx.ui.component.LocalAppHazeState
import zr.darkniusx.ui.component.RootDialogsProvider
import zr.darkniusx.ui.theme.AZenithTheme
import zr.darkniusx.ui.util.BgmManager
import zr.darkniusx.ui.util.TapHapticState

/** Separate from [zr.darkniusx.MainActivity] so the manager never inherits Game Space's landscape immersive window. */
class ZXGameSpaceActivity : ComponentActivity() {

    companion object {
        private const val TRIGGER_THRESHOLD = 0.5f
    }

    // Shared between digital key and analog axis paths so controllers reporting both cannot double-toggle.
    private var l2Held = false
    private var r2Held = false
    private var introCompleted = false

    /** Feed a synthesized L2/R2 key through this window so the hub's key handler sees it. */
    private fun emitTrigger(down: Boolean, keyCode: Int) {
        val now = SystemClock.uptimeMillis()
        val action = if (down) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP
        super.dispatchKeyEvent(KeyEvent(now, now, action, keyCode, 0))
        Log.d("PAD", "trigger synth key=$keyCode down=$down")
    }

    /** Synthesized direction keys must dispatch through this window, not the manager's. */
    private fun wireGamepadDirectionRepeat() {
        GamepadDirectionRepeat.sendKey = { code, action, repeat ->
            val now = android.os.SystemClock.uptimeMillis()
            super@ZXGameSpaceActivity.dispatchKeyEvent(KeyEvent(now, now, action, code, repeat))
        }
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        GameSpaceInputSource.onTouchEvent(event)
        return super.dispatchTouchEvent(event)
    }

    private fun isSystemKey(keyCode: Int): Boolean = when (keyCode) {
        KeyEvent.KEYCODE_HOME,
        KeyEvent.KEYCODE_POWER,
        KeyEvent.KEYCODE_SLEEP,
        KeyEvent.KEYCODE_WAKEUP,
        KeyEvent.KEYCODE_VOLUME_UP,
        KeyEvent.KEYCODE_VOLUME_DOWN,
        KeyEvent.KEYCODE_VOLUME_MUTE,
        KeyEvent.KEYCODE_APP_SWITCH,
        KeyEvent.KEYCODE_SYSRQ,
        KeyEvent.KEYCODE_ASSIST,
        KeyEvent.KEYCODE_VOICE_ASSIST -> true
        else -> false
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (GameLaunchInputLock.isLocked && !isSystemKey(event.keyCode)) {
            GamepadDirectionRepeat.release()
            return true
        }
        GameSpaceInputSource.onKeyEvent(event)
        // Keep shared L2/R2 state in sync and swallow duplicates already synthesized from the analog axis.
        if (event.keyCode == KeyEvent.KEYCODE_BUTTON_L2 ||
            event.keyCode == KeyEvent.KEYCODE_BUTTON_R2
        ) {
            val isL2 = event.keyCode == KeyEvent.KEYCODE_BUTTON_L2
            val held = if (isL2) l2Held else r2Held
            when (event.action) {
                KeyEvent.ACTION_DOWN -> {
                    GamepadInput.onDpadKey()
                    if (event.repeatCount == 0) {
                        if (held) {
                            Log.d("PAD", "trigger duplicate key ignored key=${event.keyCode}")
                            return true
                        }
                        if (isL2) l2Held = true else r2Held = true
                    }
                }
                KeyEvent.ACTION_UP -> {
                    if (isL2) l2Held = false else r2Held = false
                }
            }
        }
        if (event.keyCode == KeyEvent.KEYCODE_BUTTON_B || event.keyCode == KeyEvent.KEYCODE_ESCAPE) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                onBackPressedDispatcher.onBackPressed()
            }
            return true
        }
        // Route physical left/right through the accelerating repeat pipeline so holding sweeps the ribbon.
        if (event.keyCode == KeyEvent.KEYCODE_DPAD_LEFT ||
            event.keyCode == KeyEvent.KEYCODE_DPAD_RIGHT
        ) {
            when (event.action) {
                KeyEvent.ACTION_DOWN -> {
                    GamepadInput.onDpadKey()
                    GamepadDirectionRepeat.onDirectionDown(event.keyCode)
                }
                KeyEvent.ACTION_UP -> GamepadDirectionRepeat.releaseIf(event.keyCode)
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (GameLaunchInputLock.isLocked) {
            GamepadDirectionRepeat.release()
            return true
        }
        val source = event.source
        val isJoystick = source and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
        val isGamepad = source and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD
        if (event.action == MotionEvent.ACTION_MOVE && (isJoystick || isGamepad)) {
            // Many gamepads report L2/R2 only as motion axes, so synthesize digital key events for the hub.
            val l2Value = maxOf(
                event.getAxisValue(MotionEvent.AXIS_LTRIGGER),
                event.getAxisValue(MotionEvent.AXIS_BRAKE)
            )
            val r2Value = maxOf(
                event.getAxisValue(MotionEvent.AXIS_RTRIGGER),
                event.getAxisValue(MotionEvent.AXIS_GAS)
            )
            val l2Down = l2Value >= TRIGGER_THRESHOLD
            val r2Down = r2Value >= TRIGGER_THRESHOLD
            if (l2Down != l2Held) {
                l2Held = l2Down
                if (l2Down) GameSpaceInputSource.onMotionEvent(event)
                emitTrigger(l2Down, KeyEvent.KEYCODE_BUTTON_L2)
            }
            if (r2Down != r2Held) {
                r2Held = r2Down
                if (r2Down) GameSpaceInputSource.onMotionEvent(event)
                emitTrigger(r2Down, KeyEvent.KEYCODE_BUTTON_R2)
            }
            GameSpaceGamepadMotion.handleStickAndHatMotion(event)
            return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            overrideActivityTransition(OVERRIDE_TRANSITION_OPEN, 0, 0)
        } else {
            @Suppress("DEPRECATION")
            overridePendingTransition(0, 0)
        }
        StatusBarGuard.restoreIfPending(this)
        wireGamepadDirectionRepeat()
        TapHapticState.init(this)
        volumeControlStream = android.media.AudioManager.STREAM_MUSIC
        zr.darkniusx.ui.util.AudioUtil.isGameHubActive = true
        zr.darkniusx.ui.util.AudioUtil.init(this)
        BgmManager.init(this)

        // Black window background avoids a flash during handoff from MainActivity before the first Compose frame.
        window.setBackgroundDrawable(ColorDrawable(Color.BLACK))
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val attrib = window.attributes
            attrib.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            window.attributes = attrib
        }
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }

        if (ZXSidePanelService.isForceSidepanelEnabled() && !ZXSidePanelService.isServiceActive) {
            ZXSidePanelService.show(this)
        }

        setContent {
            AZenithTheme {
                val context = LocalContext.current
                val settingsPrefs = remember {
                    context.getSharedPreferences("settings", Context.MODE_PRIVATE)
                }
                var isBlurEnabled by remember {
                    mutableStateOf(settingsPrefs.getBoolean("expressive_blur_ui", false))
                }
                val hazeState = remember { HazeState() }
                val activeDialogCount = remember { mutableStateOf(0) }
                val snackbarHostState = remember { SnackbarHostState() }

                DisposableEffect(settingsPrefs) {
                    val listener = SharedPreferences.OnSharedPreferenceChangeListener { prefs, key ->
                        if (key == "expressive_blur_ui") {
                            val newBlur = prefs.getBoolean("expressive_blur_ui", false)
                            if (isBlurEnabled != newBlur) isBlurEnabled = newBlur
                        }
                    }
                    settingsPrefs.registerOnSharedPreferenceChangeListener(listener)
                    onDispose {
                        settingsPrefs.unregisterOnSharedPreferenceChangeListener(listener)
                    }
                }

                CompositionLocalProvider(
                    LocalAppHazeState provides hazeState,
                    LocalAppBlurEnabled provides isBlurEnabled,
                    LocalActiveDialogCount provides activeDialogCount,
                    LocalGameSpaceSnackbarHostState provides snackbarHostState
                ) {
                    RootDialogsProvider {
                        ZXGameSpaceShell(
                            onExit = { finish() },
                            onExitApp = { finishAffinity() },
                            onIntroFinished = {
                                if (!introCompleted) {
                                    introCompleted = true
                                    if (lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED)) {
                                        BgmManager.onActivityResume(this@ZXGameSpaceActivity)
                                    }
                                }
                            },
                            snackbarHostState = snackbarHostState
                        )
                    }
                }
            }
        }
    }

    override fun finish() {
        super.finish()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            overrideActivityTransition(OVERRIDE_TRANSITION_CLOSE, 0, 0)
        } else {
            @Suppress("DEPRECATION")
            overridePendingTransition(0, 0)
        }
    }

    override fun onStart() {
        super.onStart()
        StatusBarGuard.restoreIfPending(this)
    }

    override fun onResume() {
        super.onResume()
        StatusBarGuard.restoreIfPending(this)
        // Reclaim direction-key dispatch after returning from another activity.
        wireGamepadDirectionRepeat()
        ZXSidePanelService.hide(this)
        zr.darkniusx.ui.util.AudioUtil.onActivityResume(this)
        if (introCompleted) {
            BgmManager.onActivityResume(this)
        }
    }

    override fun onPause() {
        super.onPause()
        GamepadDirectionRepeat.release()
        GamepadStickScroll.reset()
        zr.darkniusx.ui.util.AudioUtil.onActivityPause()
        BgmManager.onActivityPause()
    }

    override fun onDestroy() {
        super.onDestroy()
        GameLaunchInputLock.isLocked = false
        zr.darkniusx.ui.util.AudioUtil.isGameHubActive = false
        zr.darkniusx.ui.util.AudioUtil.release()
        BgmManager.onDestroy()
    }
}
