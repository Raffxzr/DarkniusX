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

import android.os.SystemClock
import android.util.Log
import android.view.InputDevice
import android.view.KeyEvent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.sign

/** Current row shape so focus outlines match the row's corners. */
val LocalRowShape = compositionLocalOf<Shape> { RoundedCornerShape(4.dp) }

/** False while a subscreen covers the pager, since hidden pager pages stay composed and would otherwise answer shortcuts. */
val LocalMainPagerActive = compositionLocalOf { true }

/** Index of the pager page a screen is composed as; -1 outside the pager. */
val LocalPagerPageIndex = compositionLocalOf { -1 }

/** Active focus scope key for the current screen (e.g. "page:0" or per-screen id). */
val LocalGamepadFocusScope = compositionLocalOf<String?> { null }

/**
 * Disables gamepad focus outlines, activation publishing, and entry seeding in a subtree (e.g. GameSpace).
 * D-pad shortcuts and Activity back/search keys remain active.
 */
val LocalGamepadFocusEnabled = compositionLocalOf { true }

/** Logical gamepad actions; physical keycodes are mapped exclusively in [GamepadKeymap]. */
enum class GamepadAction {
    DPAD_UP, DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT,
    CONFIRM,      // Cross / A          -> click or toggle the focused row
    BACK,         // Circle / B         -> close overlay -> close search -> pop
    SEARCH,       // Square / X         -> toggle search
    TOP_ACTION,   // Triangle / Y       -> toggle the action beside search
    PAGE_PREV,    // L1                 -> previous pager page
    PAGE_NEXT,    // R1                 -> next pager page
    NONE
}

/** Maps gamepad keycodes and keyboard/TV-remote aliases (arrows, Enter, Escape) to [GamepadAction]. */
object GamepadKeymap {
    fun map(keyCode: Int): GamepadAction = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_UP -> GamepadAction.DPAD_UP
        KeyEvent.KEYCODE_DPAD_DOWN -> GamepadAction.DPAD_DOWN
        KeyEvent.KEYCODE_DPAD_LEFT -> GamepadAction.DPAD_LEFT
        KeyEvent.KEYCODE_DPAD_RIGHT -> GamepadAction.DPAD_RIGHT

        KeyEvent.KEYCODE_BUTTON_A,
        KeyEvent.KEYCODE_DPAD_CENTER,
        KeyEvent.KEYCODE_ENTER,
        KeyEvent.KEYCODE_NUMPAD_ENTER -> GamepadAction.CONFIRM

        KeyEvent.KEYCODE_BUTTON_B,
        KeyEvent.KEYCODE_BUTTON_SELECT,
        KeyEvent.KEYCODE_ESCAPE -> GamepadAction.BACK

        KeyEvent.KEYCODE_BUTTON_X -> GamepadAction.SEARCH

        KeyEvent.KEYCODE_BUTTON_Y -> GamepadAction.TOP_ACTION

        KeyEvent.KEYCODE_BUTTON_L1 -> GamepadAction.PAGE_PREV
        KeyEvent.KEYCODE_BUTTON_R1 -> GamepadAction.PAGE_NEXT
        else -> GamepadAction.NONE
    }

    /** KeyUps that have to be swallowed so a handled shortcut cannot fire twice. */
    fun consumesKeyUp(action: GamepadAction): Boolean = when (action) {
        GamepadAction.BACK,
        GamepadAction.SEARCH,
        GamepadAction.TOP_ACTION,
        GamepadAction.PAGE_PREV,
        GamepadAction.PAGE_NEXT,
        GamepadAction.CONFIRM -> true
        else -> false
    }
}

object GamepadInput {
    /** True while a d-pad / gamepad is driving the UI. A finger going down clears it. */
    var dpadMode: Boolean by mutableStateOf(false)
        private set

    /** A gamepad or d-pad-capable device is attached. */
    var controllerConnected: Boolean by mutableStateOf(false)
        private set

    val active: Boolean get() = dpadMode

    fun onDpadKey() {
        if (!dpadMode) dpadMode = true
    }

    fun onTouch() {
        if (dpadMode) dpadMode = false
    }

    fun onControllerPresence(connected: Boolean) {
        if (controllerConnected != connected) controllerConnected = connected
    }

    fun hasDpadDevice(): Boolean = InputDevice.getDeviceIds().any { id ->
        val device = InputDevice.getDevice(id) ?: return@any false
        if (!device.isEnabled || device.isVirtual) return@any false
        val sources = device.sources
        sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
            (sources and InputDevice.SOURCE_DPAD == InputDevice.SOURCE_DPAD && device.isExternal)
    }
}

/** Vertical right-stick scroll (positive = down); values below [REST_SNAP] snap to 0 to prevent stick-drift creep. */
object GamepadStickScroll {
    const val DEADZONE = 0.15f
    private const val REST_SNAP = 0.04f

    var axisY by mutableStateOf(0f)
        private set

    /** Called from the Activity's dispatchGenericMotionEvent. */
    fun onAxisY(value: Float) {
        axisY = if (abs(value) < REST_SNAP) 0f else value
    }

    /** Centres the axis, e.g. when the app is paused or a controller detaches. */
    fun reset() {
        if (axisY != 0f) axisY = 0f
    }
}

/** Focus-manager helpers for focus restoration; stick movement itself routes through [GamepadDirectionRepeat]. */
object GamepadStickNav {
    var focusManager: FocusManager? = null

    fun moveFocus(direction: FocusDirection): Boolean =
        runCatching { focusManager?.moveFocus(direction) == true }.getOrDefault(false)

    fun moveFocusNext(): Boolean = moveFocus(FocusDirection.Next)

    fun reset() {
        GamepadDirectionRepeat.release()
    }
}

/**
 * Unified direction pipeline for physical D-pad, hat switch, and left stick via synthesized key events to [sendKey].
 * Accelerates hold-repeat interval for fast list traversal and smooth stepless slider sweeping.
 */
object GamepadDirectionRepeat {
    private const val FIRST_REPEAT_MS = 180L
    private const val MIN_REPEAT_MS = 24L
    private const val ACCEL_STEPS = 6

    /** Delivered as (keyCode, KeyEvent.ACTION_*, repeatCount) to the Activity. */
    var sendKey: ((Int, Int, Int) -> Unit)? = null

    var active: Int? by mutableStateOf(null)
        private set

    private var nextAt = 0L
    private var repeat = 0

    fun onDirectionDown(keyCode: Int, now: Long = SystemClock.uptimeMillis()) {
        if (active == keyCode) return
        if (active != null) release()
        active = keyCode
        repeat = 0
        nextAt = now + FIRST_REPEAT_MS
        sendKey?.invoke(keyCode, KeyEvent.ACTION_DOWN, 0)
    }

    /** Called once per frame while a direction is held. */
    fun tick(now: Long = SystemClock.uptimeMillis()) {
        val key = active ?: return
        if (now < nextAt) return
        repeat++
        sendKey?.invoke(key, KeyEvent.ACTION_DOWN, repeat)
        val progress = repeat.coerceAtMost(ACCEL_STEPS).toFloat() / ACCEL_STEPS
        val interval = FIRST_REPEAT_MS - (FIRST_REPEAT_MS - MIN_REPEAT_MS) * progress
        nextAt = now + interval.toLong()
    }

    fun releaseIf(keyCode: Int) {
        if (active == keyCode) release()
    }

    fun release() {
        val key = active ?: return
        sendKey?.invoke(key, KeyEvent.ACTION_UP, 0)
        active = null
        repeat = 0
    }
}

/**
 * Active-screen gamepad action registry, keyed by per-screen token so stale pages cannot clear newer handlers.
 * Pager-level behavior (L1/R1, global back) is published once by the main screen.
 */
object GamepadShortcuts {
    /** One screen's handlers. Mutated in place by [RegisterGamepadActions]. */
    class Actions {
        var hasSearch: Boolean = false
        var isSearchOpen: Boolean = false
        var onSearchToggle: (() -> Unit)? = null
        var onSearchClose: (() -> Unit)? = null

        var hasTopAction: Boolean = false
        var isTopActionOpen: Boolean = false
        /** Implemented as a toggle by the screen (open when closed, close when open). */
        var onTopAction: (() -> Unit)? = null

        /** Close a dialog/sheet owned by this screen. Returns true when something closed. */
        var onCloseOverlay: (() -> Boolean)? = null
        /** Screen-specific back, e.g. a search screen popping itself. */
        var onBack: (() -> Boolean)? = null

        /** The screen's list, scrolled by the right stick post-frame. */
        var scrollState: LazyListState? = null
        var shiftableScrollState: ScrollState? = null
        /** Also called with the per-frame delta, so app bars can collapse/expand. */
        var onScrollDelta: ((Float) -> Unit)? = null
        var scrollDeadzone: Float = GamepadStickScroll.DEADZONE
        var scrollSpeedPxPerSecond: Float = 2200f
    }

    private var currentToken: Any? = null
    private var currentActions: Actions? = null

    val actions: Actions? get() = currentActions

    fun register(token: Any, actions: Actions) {
        currentToken = token
        currentActions = actions
    }

    fun unregister(token: Any) {
        if (currentToken === token) {
            currentToken = null
            currentActions = null
        }
    }

    // Global state published by the root and main screen.

    /** True while any dialog (in-composition or its own window) is up. */
    var isDialogOpen: Boolean = false

    /** Main pager state, only meaningful while [isOnMainPager]. */
    var isOnMainPager: Boolean = false
    var pageIndex: Int = 0
    var pageCount: Int = 0
    /** Ask the main screen to animate to a page; null outside the pager. */
    var onPageTarget: ((Int) -> Unit)? = null
    /** Last-resort Circle: pop the current subscreen. Returns true when handled. */
    var onGlobalBack: (() -> Boolean)? = null

    // Focused row activation.

    private var activationToken: Any? = null
    private var activation: (() -> Unit)? = null
    private var lastFocusSoundToken: Any? = null

    /**
     * Per-requester activation cache so focus restoration can re-publish a callback after a dialog/sheet closes.
     * Needed because separate dialog windows overwrite [activation] without triggering focus loss on the row behind them.
     */
    private val activationByRequester = HashMap<Any, () -> Unit>()

    /** True when focus sits on an outlined content row / switch / slider / button. */
    val hasRowFocus: Boolean get() = activationToken != null

    /** True when the root gamepad container has any focus (for restore heuristics). */
    var rootHasFocus: Boolean by mutableStateOf(false)

    fun publishActivation(token: Any, callback: (() -> Unit)?) {
        val focusMoved = token !== lastFocusSoundToken
        activationToken = token
        activation = callback
        if (callback != null) activationByRequester[token] = callback
        GamepadFocusNav.publishLastFocusedToken(token)
        if (focusMoved) {
            lastFocusSoundToken = token
            if (GamepadInput.active) {
                zr.darkniusx.ui.util.AudioUtil.playFocusMove()
            }
        }
    }

    fun clearActivation(token: Any) {
        if (activationToken === token) {
            activationToken = null
            activation = null
            lastFocusSoundToken = null
        }
        // Keep [activationByRequester] intact so restore can re-publish if a dialog window clears focus.
    }

    /** Re-publish a remembered activation when focus is restored to [token]. */
    fun reassertActivation(token: Any): Boolean {
        val callback = activationByRequester[token] ?: return false
        activationToken = token
        activation = callback
        lastFocusSoundToken = token
        Log.d("PAD", "activation reassert focusKeyRemembered token=${token.javaClass.simpleName}")
        return true
    }

    fun forgetActivation(token: Any) {
        activationByRequester.remove(token)
    }

    fun activateFocused(): Boolean {
        val callback = activation ?: return false
        callback()
        return true
    }

    // Held CONFIRM state lives here because gamepadKeyWatch has no Composition to remember state in.
    // Releasing Cross after HOLD_MS triggers the row's optional long-press action.

    private const val HOLD_MS = 350L
    private var confirmDownAt = 0L
    private var holdActivation: (() -> Unit)? = null

    fun noteConfirmDown() {
        confirmDownAt = SystemClock.uptimeMillis()
    }

    /** True when the just-released Cross had been held past [HOLD_MS]. */
    fun consumeConfirmHeld(): Boolean {
        val held = confirmDownAt != 0L && SystemClock.uptimeMillis() - confirmDownAt >= HOLD_MS
        confirmDownAt = 0L
        return held
    }

    fun publishHoldActivation(token: Any, callback: (() -> Unit)?) {
        if (activationToken === token) holdActivation = callback
    }

    fun clearHoldActivation(token: Any) {
        if (activationToken === token) holdActivation = null
    }

    fun activateHeld(): Boolean {
        val callback = holdActivation ?: return false
        holdActivation = null
        callback()
        return true
    }
}

/** Per-row horizontal D-pad policy: blocked directions are consumed by [gamepadKeyWatch] to protect the pager. */
enum class HorizontalNav {
    BLOCK_BOTH,
    BLOCK_LEFT,
    BLOCK_RIGHT,
    PASS_BOTH
}

/** Saved focus identity for a scope so it can be restored after recomposition. */
data class SavedFocus(val key: String, val index: Int? = null)

/** Tracks focus entry requesters per pager index (all pages stay composed) and restores focus across screen transitions. */
object GamepadFocusNav {
    var pageEntry: FocusRequester? by mutableStateOf(null)
        private set

    var lastEntry: FocusRequester? by mutableStateOf(null)
        private set

    /** Index of the pager page on screen; -1 when not on the pager. */
    var currentPage by mutableIntStateOf(-1)

    fun publishPageEntry(page: Int, requester: FocusRequester) {
        if (page >= 0) pageEntries[page] = requester else publishLastEntry(requester)
    }

    fun clearPageEntry(page: Int, requester: FocusRequester) {
        if (page >= 0) {
            if (pageEntries[page] === requester) pageEntries.remove(page)
        } else if (lastEntry === requester) {
            lastEntry = null
        }
    }

    fun publishLastEntry(requester: FocusRequester?) {
        if (lastEntry !== requester) lastEntry = requester
        if (requester != null) pageEntry = requester
    }

    private val pageEntries = HashMap<Int, FocusRequester>()

    /** True when the focused node is a slider, which owns D-pad left/right. */
    var focusedSlider: Boolean = false
        private set

    fun publishFocusedSlider(focused: Boolean) {
        focusedSlider = focused
    }

    var horizontalNav: HorizontalNav = HorizontalNav.BLOCK_BOTH
        private set
    private var horizontalNavOwner: Any? = null

    fun publishHorizontalNav(token: Any, nav: HorizontalNav) {
        horizontalNavOwner = token
        horizontalNav = nav
    }

    fun clearHorizontalNav(token: Any) {
        if (horizontalNavOwner === token) {
            horizontalNavOwner = null
            horizontalNav = HorizontalNav.BLOCK_BOTH
        }
    }

    fun isHorizontalBlocked(left: Boolean): Boolean = when (horizontalNav) {
        HorizontalNav.BLOCK_BOTH -> true
        HorizontalNav.BLOCK_LEFT -> left
        HorizontalNav.BLOCK_RIGHT -> !left
        HorizontalNav.PASS_BOTH -> false
    }

    /** Last focused row key per scope ("page:<index>" or standalone screen scope). */
    val lastKeyByScope = mutableStateMapOf<String, String>()
    private val lastIndexByScope = HashMap<String, Int>()
    private val pendingRestoreScopes = mutableStateMapOf<String, Boolean>()
    private val requestersByScope = HashMap<String, MutableMap<String, FocusRequester>>()

    fun currentScope(): String? =
        if (currentPage >= 0) "page:$currentPage" else lastEntryScope

    /** Scope associated with the active standalone screen entry, if any. */
    var lastEntryScope: String? = null

    fun registerFocusRequester(scope: String, key: String, requester: FocusRequester) {
        val bucket = requestersByScope.getOrPut(scope) { HashMap() }
        bucket[key] = requester
    }

    fun unregisterFocusRequester(scope: String, key: String, requester: FocusRequester) {
        val bucket = requestersByScope[scope] ?: return
        if (bucket[key] === requester) {
            bucket.remove(key)
            if (bucket.isEmpty()) requestersByScope.remove(scope)
        }
    }

    fun requesterFor(scope: String, key: String): FocusRequester? =
        requestersByScope[scope]?.get(key)

    fun saveFocusKey(scope: String, key: String, index: Int?) {
        lastKeyByScope[scope] = key
        if (index != null) lastIndexByScope[scope] = index else lastIndexByScope.remove(scope)
        Log.d("PAD", "saveFocus scope=$scope key=$key index=$index")
    }

    fun savedKey(scope: String): String? = lastKeyByScope[scope]
    fun savedIndex(scope: String): Int? = lastIndexByScope[scope]

    fun markRestorePending(scope: String) {
        pendingRestoreScopes[scope] = true
    }

    fun clearRestorePending(scope: String) {
        pendingRestoreScopes.remove(scope)
    }

    fun isRestorePending(scope: String): Boolean = pendingRestoreScopes[scope] == true

    /**
     * Restores [scope]'s saved focus key directly if composed, or scrolls to its saved index and marks restore pending.
     * Returns true when focus was requested or a deferred claim was initiated.
     */
    fun restoreSavedFocus(scope: String): Boolean {
        val key = lastKeyByScope[scope] ?: return false
        val requester = requesterFor(scope, key)
        if (requester != null) {
            val got = runCatching { requester.requestFocus() }.getOrDefault(false)
            Log.d("PAD", "restoreSavedFocus direct scope=$scope key=$key got=$got")
            if (got) {
                // requestFocus on an already-focused row emits no focus event, so re-publish its activation explicitly.
                GamepadShortcuts.reassertActivation(requester)
                clearRestorePending(scope)
                return true
            }
        }
        markRestorePending(scope)
        val index = lastIndexByScope[scope]
        Log.d("PAD", "restoreSavedFocus pending scope=$scope key=$key index=$index")
        if (index != null) {
            val ls = GamepadShortcuts.actions?.scrollState
            if (ls != null) {
                MainScope().launch { runCatching { ls.scrollToItem(index) } }
            }
        }
        // A composed matching node will claim focus via gamepadFocusOutline.
        return true
    }

    private val focusHistory = ArrayDeque<FocusRequester>()

    fun lastFocusedRequester(): FocusRequester? = focusHistory.lastOrNull()

    fun publishLastFocused(requester: FocusRequester) {
        publishLastFocusedToken(requester)
    }

    fun publishLastFocusedToken(token: Any) {
        if (token is FocusRequester) {
            focusHistory.remove(token)
            focusHistory.addLast(token)
            while (focusHistory.size > 8) focusHistory.removeFirst()
        }
    }

    /** Focuses [page]'s entry container then steps inward so the outline lands on the first content row. */
    fun requestPageEntry(page: Int): Boolean {
        val requester = pageEntries[page]
        val focused = requester != null &&
            runCatching { requester.requestFocus() }.getOrDefault(false)
        if (!focused) return restoreFocus()
        GamepadStickNav.moveFocus(FocusDirection.Next) ||
            GamepadStickNav.moveFocus(FocusDirection.Down) ||
            GamepadStickNav.moveFocus(FocusDirection.Enter)
        return true
    }

    fun forget(requester: FocusRequester) {
        focusHistory.remove(requester)
        if (lastEntry === requester) lastEntry = null
        if (pageEntry === requester) pageEntry = null
        pageEntries.values.remove(requester)
    }

    /** Re-seeds focus in order: saved scope key, focus history, page/screen entry, then generic Next. */
    fun restoreFocus(): Boolean {
        if (!GamepadInput.active) return false
        val scope = currentScope()
        if (scope != null && lastKeyByScope.containsKey(scope)) {
            val restoredByKey = restoreSavedFocus(scope)
            if (restoredByKey && !isRestorePending(scope)) {
                Log.d("PAD", "restoreFocus saved-key scope=$scope")
                return true
            }
            if (isRestorePending(scope)) {
                Log.d("PAD", "restoreFocus saved-key pending scope=$scope")
                return true
            }
        }

        val currentPageEntry = pageEntries[currentPage]
        val candidates = focusHistory.toList().asReversed() +
            listOfNotNull(currentPageEntry, lastEntry, pageEntry)
        val restored = candidates.any { candidate ->
            val got = runCatching { candidate.requestFocus() }.getOrDefault(false)
            if (got) GamepadShortcuts.reassertActivation(candidate)
            got
        }
        if (restored) {
            if (scope != null) clearRestorePending(scope)
            // Step from the invisible entry container into the first outlined row so a visible ring appears.
            if (!GamepadShortcuts.hasRowFocus) {
                GamepadStickNav.moveFocus(FocusDirection.Next) ||
                    GamepadStickNav.moveFocus(FocusDirection.Down) ||
                    GamepadStickNav.moveFocus(FocusDirection.Enter)
            }
            Log.d("PAD", "restoreFocus candidate scope=$scope rowFocus=${GamepadShortcuts.hasRowFocus}")
            return true
        }
        val moved = GamepadStickNav.moveFocusNext()
        Log.d("PAD", "restoreFocus fallback scope=$scope moved=$moved rowFocus=${GamepadShortcuts.hasRowFocus}")
        return moved
    }
}

/** Excludes a container subtree or clickable control from D-pad focus search while keeping touch clicks active. */
fun Modifier.gamepadNotFocusable(): Modifier = this.focusProperties { canFocus = false }

/** Publishes a Cross activation callback without drawing a focus outline, for subtrees where [LocalGamepadFocusEnabled] is false. */
@Composable
fun Modifier.gamepadActivation(onActivate: () -> Unit): Modifier {
    val requester = remember { FocusRequester() }
    val activationState = rememberUpdatedState(onActivate)
    DisposableEffect(requester) {
        onDispose {
            GamepadShortcuts.clearActivation(requester)
            GamepadShortcuts.forgetActivation(requester)
        }
    }
    return this
        .onFocusChanged { focusState ->
            if (focusState.isFocused) {
                GamepadShortcuts.publishActivation(requester) { activationState.value() }
            } else {
                GamepadShortcuts.clearActivation(requester)
            }
        }
        .focusRequester(requester)
}

/**
 * Draws the gamepad focus ring (only while [GamepadInput.active]) and publishes [onActivate] for Cross, since Compose clickable ignores BUTTON_A.
 * Set [slider] when the control owns D-pad left/right input.
 */
@Composable
fun Modifier.gamepadFocusOutline(
    shape: Shape = LocalRowShape.current,
    width: Dp = 2.dp,
    register: Boolean = false,
    slider: Boolean = false,
    horizontalNav: HorizontalNav = HorizontalNav.BLOCK_BOTH,
    focusKey: String? = null,
    focusIndex: Int? = null,
    onActivate: (() -> Unit)? = null,
    onHoldActivate: (() -> Unit)? = null,
): Modifier {
    // Opted-out subtrees return bare modifier so touch handlers stay intact without focus nodes.
    if (!LocalGamepadFocusEnabled.current) return this
    val requester = remember { FocusRequester() }
    val activationState = rememberUpdatedState(onActivate)
    val holdActivationState = rememberUpdatedState(onHoldActivate)
    val horizontalNavState = rememberUpdatedState(horizontalNav)
    val pagerPage = LocalPagerPageIndex.current
    val scope = if (pagerPage >= 0) "page:$pagerPage" else GamepadFocusNav.lastEntryScope
    val focusKeyState = rememberUpdatedState(focusKey)
    val focusIndexState = rememberUpdatedState(focusIndex)
    var focused by remember { mutableStateOf(false) }
    val alpha by animateFloatAsState(
        targetValue = if (focused && GamepadInput.active) 1f else 0f,
        animationSpec = tween(durationMillis = 180),
        label = "GamepadFocusOutline"
    )
    DisposableEffect(requester) {
        onDispose {
            GamepadFocusNav.forget(requester)
            GamepadShortcuts.forgetActivation(requester)
        }
    }

    if (scope != null && focusKey != null) {
        DisposableEffect(scope, focusKey, requester) {
            GamepadFocusNav.registerFocusRequester(scope, focusKey, requester)
            onDispose { GamepadFocusNav.unregisterFocusRequester(scope, focusKey, requester) }
        }
        LaunchedEffect(scope, focusKey, GamepadFocusNav.savedKey(scope), GamepadFocusNav.isRestorePending(scope)) {
            val saved = GamepadFocusNav.savedKey(scope)
            if (saved == focusKey && GamepadFocusNav.isRestorePending(scope)) {
                withFrameNanos { }
                val got = runCatching { requester.requestFocus() }.getOrDefault(false)
                Log.d("PAD", "claimFocus scope=$scope key=$focusKey got=$got")
                if (got) GamepadFocusNav.clearRestorePending(scope)
            }
        }
    }

    return this
        .onFocusChanged { focusState ->
            focused = focusState.isFocused
            if (focusState.isFocused) {
                if (register) GamepadFocusNav.publishLastFocused(requester)
                if (scope != null) {
                    val key = focusKeyState.value
                    if (key != null) {
                        GamepadFocusNav.saveFocusKey(scope, key, focusIndexState.value)
                        GamepadFocusNav.clearRestorePending(scope)
                    }
                }
                GamepadShortcuts.publishActivation(requester) { activationState.value?.invoke() }
                GamepadShortcuts.publishHoldActivation(requester) { holdActivationState.value?.invoke() }
                Log.d("PAD", "activation published focusKey=${focusKeyState.value} hasCallback=${activationState.value != null}")
                GamepadFocusNav.publishHorizontalNav(requester, horizontalNavState.value)
                if (slider) GamepadFocusNav.publishFocusedSlider(true)
            } else {
                if (slider) GamepadFocusNav.publishFocusedSlider(false)
                GamepadFocusNav.clearHorizontalNav(requester)
                GamepadShortcuts.clearHoldActivation(requester)
                GamepadShortcuts.clearActivation(requester)
                Log.d("PAD", "activation cleared focusKey=${focusKeyState.value}")
            }
        }
        .focusRequester(requester)
        .focusable()
        .then(
            if (alpha > 0.01f) {
                Modifier.border(
                    width = width,
                    color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha),
                    shape = shape
                )
            } else {
                Modifier
            }
        )
}

/** Focus entry point for a pager page ([page] >= 0) or standalone screen ([page] = -1); only the active page seeds focus. */
@Composable
fun Modifier.gamepadScreenEntry(page: Int = -1, scopeKey: String? = null): Modifier {
    val focusEnabled = LocalGamepadFocusEnabled.current
    val requester = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    var entered by remember { mutableStateOf(false) }
    val standaloneScope = remember { "screen:${System.identityHashCode(Any())}" }
    val scope = scopeKey ?: if (page >= 0) "page:$page" else standaloneScope
    val pagerActive = LocalMainPagerActive.current
    val isActiveScreen = if (page >= 0) (pagerActive && page == GamepadFocusNav.currentPage) else true

    DisposableEffect(page, requester, scope) {
        GamepadFocusNav.publishPageEntry(page, requester)
        if (page < 0) GamepadFocusNav.lastEntryScope = scope
        onDispose { GamepadFocusNav.clearPageEntry(page, requester) }
    }

    LaunchedEffect(isActiveScreen) {
        if (!isActiveScreen) {
            entered = false
        } else if (focusEnabled && GamepadInput.dpadMode) {
            // Restore saved focus when returning to an already-composed screen/page.
            Log.d("PAD", "screenEntry reactivate scope=$scope page=$page")
            withFrameNanos { }
            GamepadFocusNav.restoreFocus()
        }
    }

    LaunchedEffect(
        GamepadInput.dpadMode,
        pagerActive,
        page,
        GamepadFocusNav.currentPage
    ) {
        GamepadFocusNav.publishLastEntry(requester)
        if (page < 0) GamepadFocusNav.lastEntryScope = scope
        val canSeed = focusEnabled && GamepadInput.dpadMode && isActiveScreen
        if (!canSeed) return@LaunchedEffect

        val seedStart = SystemClock.uptimeMillis()
        withFrameNanos { }
        if (entered) return@LaunchedEffect
        Log.d("PAD", "screenEntry seed start scope=$scope page=$page")

        // Bail out if focus restored or a saved key is pending; generic seeding would focus row 0 and overwrite the saved key.
        if (GamepadFocusNav.restoreFocus() &&
            (GamepadShortcuts.hasRowFocus || GamepadFocusNav.isRestorePending(scope))
        ) {
            Log.d(
                "PAD",
                "screenEntry restored scope=$scope page=$page " +
                    "rowFocus=${GamepadShortcuts.hasRowFocus} " +
                    "pending=${GamepadFocusNav.isRestorePending(scope)} " +
                    "ms=${SystemClock.uptimeMillis() - seedStart}"
            )
            return@LaunchedEffect
        }

        val tryFocus = {
            val gotEntry = runCatching { requester.requestFocus() }.getOrDefault(false)
            val stepped = if (gotEntry) {
                // Step inward from the invisible entry container so the first content row gets the focus ring.
                runCatching { focusManager.moveFocus(FocusDirection.Next) }.getOrDefault(false) ||
                    runCatching { focusManager.moveFocus(FocusDirection.Down) }.getOrDefault(false) ||
                    runCatching { focusManager.moveFocus(FocusDirection.Enter) }.getOrDefault(false)
            } else {
                runCatching { focusManager.moveFocus(FocusDirection.Next) }.getOrDefault(false) ||
                    runCatching { focusManager.moveFocus(FocusDirection.Enter) }.getOrDefault(false)
            }
            stepped || GamepadShortcuts.hasRowFocus
        }

        if (tryFocus()) {
            Log.d(
                "PAD",
                "screenEntry focused scope=$scope page=$page rowFocus=${GamepadShortcuts.hasRowFocus} " +
                    "ms=${SystemClock.uptimeMillis() - seedStart}"
            )
            return@LaunchedEffect
        }

        while (SystemClock.uptimeMillis() - seedStart < 500) {
            // Keep retrying until a content row (not just the container) takes focus, e.g. while async content loads.
            if (entered && GamepadShortcuts.hasRowFocus) return@LaunchedEffect
            delay(32)
            if (entered && GamepadShortcuts.hasRowFocus) return@LaunchedEffect
            if (tryFocus()) {
                Log.d(
                    "PAD",
                    "screenEntry focused scope=$scope page=$page rowFocus=${GamepadShortcuts.hasRowFocus} " +
                        "ms=${SystemClock.uptimeMillis() - seedStart}"
                )
                return@LaunchedEffect
            }
        }
        Log.d(
            "PAD",
            "screenEntry timeout scope=$scope page=$page rowFocus=${GamepadShortcuts.hasRowFocus} " +
                "ms=${SystemClock.uptimeMillis() - seedStart}"
        )
    }
    return this
        .focusRequester(requester)
        .focusable()
        // Deactivate standalone screen containers so D-pad search descends into rows instead of landing on the invisible wrapper.
        // Pager pages stay focusable for page-entry seeding; deactivated nodes are still searched into.
        .focusProperties { if (!focusEnabled || page < 0) canFocus = false }
        .onFocusChanged { focusState ->
            entered = focusState.hasFocus
        }
        .focusGroup()
}

/**
 * Window-level gamepad key handler: mapped keys enable dpadMode, KeyDown triggers actions, and handled KeyUps are consumed.
 * While a dialog is open, non-dismiss shortcuts are suppressed and Circle is deferred to the dialog shell.
 */
fun Modifier.gamepadKeyWatch(): Modifier = this.onPreviewKeyEvent { event ->
    val keyCode = event.nativeKeyEvent.keyCode
    val action = GamepadKeymap.map(keyCode)
    if (action == GamepadAction.NONE) return@onPreviewKeyEvent false

    GamepadInput.onDpadKey()

    val pageBefore = GamepadShortcuts.pageIndex
    val isLeftRight = action == GamepadAction.DPAD_LEFT || action == GamepadAction.DPAD_RIGHT
    val dialogOpen = GamepadShortcuts.isDialogOpen

    if (event.type == KeyEventType.KeyUp) {
        if (isLeftRight) {
            val consumed = if (dialogOpen) {
                false
            } else if (GamepadFocusNav.focusedSlider) {
                false
            } else if (!GamepadShortcuts.isOnMainPager) {
                // Subscreens have no pager underneath, so allow horizontal focus movement.
                false
            } else if (!GamepadShortcuts.hasRowFocus) {
                true
            } else {
                GamepadFocusNav.isHorizontalBlocked(action == GamepadAction.DPAD_LEFT)
            }
            Log.d(
                "PAD",
                "LR key=${event.nativeKeyEvent.keyCode} type=UP repeat=${event.nativeKeyEvent.repeatCount} " +
                    "isOnMainPager=${GamepadShortcuts.isOnMainPager} dialogOpen=$dialogOpen " +
                    "slider=${GamepadFocusNav.focusedSlider} rowFocus=${GamepadShortcuts.hasRowFocus} " +
                    "nav=${GamepadFocusNav.horizontalNav} decision=${if (consumed) "blocked" else "passed"} " +
                    "pageBefore=$pageBefore pageAfter=${GamepadShortcuts.pageIndex}"
            )
            return@onPreviewKeyEvent consumed
        }
        // Long-pressed Cross fires its hold action on KeyUp; short press fires on KeyDown below.
        if (action == GamepadAction.CONFIRM && GamepadShortcuts.consumeConfirmHeld()) {
            val result = GamepadShortcuts.activateHeld()
            Log.d("PAD", "CONFIRM hold result=$result dialog=$dialogOpen")
            if (result) return@onPreviewKeyEvent true
        }
        return@onPreviewKeyEvent GamepadKeymap.consumesKeyUp(action)
    }
    if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
    if (event.nativeKeyEvent.repeatCount != 0) {
        if (isLeftRight) {
            val consumed = if (dialogOpen) {
                false
            } else if (GamepadFocusNav.focusedSlider) {
                false
            } else if (!GamepadShortcuts.isOnMainPager) {
                // Subscreens have no pager underneath, so allow horizontal focus movement.
                false
            } else if (!GamepadShortcuts.hasRowFocus) {
                true
            } else {
                GamepadFocusNav.isHorizontalBlocked(action == GamepadAction.DPAD_LEFT)
            }
            Log.d(
                "PAD",
                "LR key=${event.nativeKeyEvent.keyCode} type=DOWN repeat=${event.nativeKeyEvent.repeatCount} " +
                    "isOnMainPager=${GamepadShortcuts.isOnMainPager} dialogOpen=$dialogOpen " +
                    "slider=${GamepadFocusNav.focusedSlider} rowFocus=${GamepadShortcuts.hasRowFocus} " +
                    "nav=${GamepadFocusNav.horizontalNav} decision=${if (consumed) "blocked" else "passed"} " +
                    "pageBefore=$pageBefore pageAfter=${GamepadShortcuts.pageIndex}"
            )
            return@onPreviewKeyEvent consumed
        }
        return@onPreviewKeyEvent false
    }

    // Seed focus before handling navigation when root is unfocused; skip while a dialog is open.
    if (!dialogOpen && !GamepadShortcuts.rootHasFocus &&
        action in setOf(
            GamepadAction.DPAD_UP, GamepadAction.DPAD_DOWN,
            GamepadAction.DPAD_LEFT, GamepadAction.DPAD_RIGHT,
            GamepadAction.CONFIRM
        )
    ) {
        GamepadFocusNav.restoreFocus()
    }

    val shortcuts = GamepadShortcuts.actions

    when (action) {
        // Back priority: dialog shell, screen overlay, open search, screen back, global back.
        GamepadAction.BACK -> {
            // Defer to the dialog shell so its animated dismiss runs instead of popping the screen.
            if (dialogOpen) {
                Log.d("PAD", "BACK: dialogOpen deferring to dialog shell")
                return@onPreviewKeyEvent false
            }
            val closedOverlay = shortcuts?.onCloseOverlay?.invoke() == true
            if (closedOverlay) {
                Log.d("PAD", "BACK: closedOverlay dialog=$dialogOpen search=${shortcuts.isSearchOpen}")
                return@onPreviewKeyEvent true
            }
            if (dialogOpen) {
                val global = GamepadShortcuts.onGlobalBack?.invoke() == true
                Log.d("PAD", "BACK: dialogOpen globalBack=$global")
                return@onPreviewKeyEvent true
            }
            if (shortcuts?.isSearchOpen == true) {
                val close = shortcuts.onSearchClose ?: shortcuts.onSearchToggle
                close?.invoke()
                Log.d("PAD", "BACK: closedSearch")
                return@onPreviewKeyEvent true
            }
            val screenBack = shortcuts?.onBack?.invoke() == true
            if (screenBack) {
                Log.d("PAD", "BACK: screenBack")
                return@onPreviewKeyEvent true
            }
            val globalBack = GamepadShortcuts.onGlobalBack?.invoke() == true
            Log.d("PAD", "BACK: globalBack=$globalBack dialog=$dialogOpen search=${shortcuts?.isSearchOpen}")
            return@onPreviewKeyEvent true
        }

        GamepadAction.SEARCH -> {
            if (dialogOpen) return@onPreviewKeyEvent true
            val s = shortcuts
            if (s != null && s.hasSearch) {
                if (s.onSearchToggle != null) {
                    s.onSearchToggle?.invoke()
                } else if (s.isSearchOpen) {
                    (s.onSearchClose ?: s.onSearchToggle)?.invoke()
                } else {
                    s.onSearchToggle?.invoke()
                }
            }
            return@onPreviewKeyEvent true
        }

        GamepadAction.TOP_ACTION -> {
            if (dialogOpen) return@onPreviewKeyEvent true
            val s = shortcuts
            if (s != null && s.hasTopAction) s.onTopAction?.invoke()
            return@onPreviewKeyEvent true
        }

        GamepadAction.PAGE_PREV, GamepadAction.PAGE_NEXT -> {
            if (dialogOpen) return@onPreviewKeyEvent true
            val onPageTarget = GamepadShortcuts.onPageTarget
            if (GamepadShortcuts.isOnMainPager && onPageTarget != null) {
                val delta = if (action == GamepadAction.PAGE_PREV) -1 else 1
                val target = (GamepadShortcuts.pageIndex + delta)
                    .coerceIn(0, GamepadShortcuts.pageCount - 1)
                if (target != GamepadShortcuts.pageIndex) onPageTarget(target)
            }
            return@onPreviewKeyEvent true
        }

        GamepadAction.CONFIRM -> {
            // Fall through when no row activation exists so focused text fields still receive Enter/center.
            GamepadShortcuts.noteConfirmDown()
            val result = GamepadShortcuts.activateFocused()
            Log.d("PAD", "CONFIRM activate result=$result dialog=$dialogOpen hasRowFocus=${GamepadShortcuts.hasRowFocus}")
            return@onPreviewKeyEvent result
        }

        GamepadAction.DPAD_LEFT, GamepadAction.DPAD_RIGHT -> {
            // On the pager, block horizontal keys per row policy (default BLOCK_BOTH) so focus cannot leak onto adjacent pages.
            // Dialogs, sliders, and subscreens pass left/right through to Compose focus.
            val consumed = if (dialogOpen) {
                false
            } else if (GamepadFocusNav.focusedSlider) {
                false
            } else if (!GamepadShortcuts.isOnMainPager) {
                false
            } else if (!GamepadShortcuts.hasRowFocus) {
                true
            } else {
                GamepadFocusNav.isHorizontalBlocked(action == GamepadAction.DPAD_LEFT)
            }
            Log.d(
                "PAD",
                "LR key=${event.nativeKeyEvent.keyCode} type=DOWN repeat=${event.nativeKeyEvent.repeatCount} " +
                    "isOnMainPager=${GamepadShortcuts.isOnMainPager} dialogOpen=$dialogOpen " +
                    "slider=${GamepadFocusNav.focusedSlider} rowFocus=${GamepadShortcuts.hasRowFocus} " +
                    "nav=${GamepadFocusNav.horizontalNav} decision=${if (consumed) "blocked" else "passed"} " +
                    "pageBefore=$pageBefore pageAfter=${GamepadShortcuts.pageIndex}"
            )
            return@onPreviewKeyEvent consumed
        }

        // Vertical focus movement is the focus system's own job.
        else -> return@onPreviewKeyEvent false
    }
}

@Composable
fun GamepadFocusRoot(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    LaunchedEffect(Unit) {
        while (true) {
            GamepadInput.onControllerPresence(GamepadInput.hasDpadDevice())
            delay(3000)
        }
    }

    val focusManager = LocalFocusManager.current
    DisposableEffect(focusManager) {
        GamepadStickNav.focusManager = focusManager
        onDispose {
            if (GamepadStickNav.focusManager === focusManager) {
                GamepadStickNav.focusManager = null
                GamepadStickNav.reset()
            }
        }
    }

    val focusEnabled = LocalGamepadFocusEnabled.current

    // Seed focus after initial layout following rotation or page swap.
    LaunchedEffect(Unit) {
        withFrameNanos { }
        if (focusEnabled && GamepadInput.dpadMode) GamepadFocusNav.restoreFocus()
    }

    LaunchedEffect(GamepadShortcuts.rootHasFocus, GamepadInput.dpadMode, GamepadShortcuts.isDialogOpen) {
        if (focusEnabled && GamepadInput.dpadMode &&
            !GamepadShortcuts.rootHasFocus && !GamepadShortcuts.isDialogOpen
        ) {
            repeat(5) {
                delay(120)
                if (GamepadShortcuts.rootHasFocus) return@LaunchedEffect
                GamepadFocusNav.restoreFocus()
            }
        }
    }

    val activeDialogCount = LocalActiveDialogCount.current
    GamepadShortcuts.isDialogOpen = activeDialogCount.value > 0

    LaunchedEffect(Unit) {
        while (isActive) {
            snapshotFlow { GamepadDirectionRepeat.active }
                .first { it != null }
            while (isActive && GamepadDirectionRepeat.active != null) {
                withFrameNanos { GamepadDirectionRepeat.tick() }
            }
        }
    }

    // Right-stick scroll loop: suspends via snapshotFlow while centered so idle frames do zero work.
    LaunchedEffect(Unit) {
        while (isActive) {
            snapshotFlow { GamepadStickScroll.axisY }
                .first { abs(it) > GamepadStickScroll.DEADZONE }

            var lastNanos = 0L
            while (isActive) {
                var delta = 0f
                var deadzone = GamepadStickScroll.DEADZONE
                withFrameNanos { frameNanos ->
                    val current = GamepadShortcuts.actions
                    deadzone = current?.scrollDeadzone ?: GamepadStickScroll.DEADZONE
                    val value = GamepadStickScroll.axisY
                    if (lastNanos != 0L && abs(value) > deadzone) {
                        val dt = (frameNanos - lastNanos) / 1_000_000_000f
                        val magnitude = (abs(value) - deadzone) / (1f - deadzone)
                        val speed = current?.scrollSpeedPxPerSecond ?: 2200f
                        delta = sign(value) * magnitude * speed * dt
                    }
                    lastNanos = frameNanos
                }

                val value = GamepadStickScroll.axisY
                if (abs(value) <= deadzone) break
                if (GamepadShortcuts.isDialogOpen) break

                if (delta != 0f) {
                    GamepadInput.onDpadKey()
                    val current = GamepadShortcuts.actions
                    current?.onScrollDelta?.invoke(delta)
                    val ls = current?.scrollState
                    if (ls != null) {
                        try { ls.scrollBy(delta) } catch (_: Throwable) {}
                    }
                    val cs = current?.shiftableScrollState
                    if (cs != null) {
                        try { cs.scrollBy(delta) } catch (_: Throwable) {}
                    }
                }
            }
        }
    }

    Box(
        modifier = modifier
            .onFocusChanged { focusState ->
                GamepadShortcuts.rootHasFocus = focusState.hasFocus || focusState.isFocused
            }
            .gamepadKeyWatch()
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        if (event.type == PointerEventType.Press) {
                            GamepadInput.onTouch()
                            // Touch is not the stick: stop any in-flight scroll.
                            GamepadStickScroll.reset()
                        }
                    }
                }
            }
    ) {
        content()
    }
}

@Composable
fun ProvideRowShape(shape: Shape, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalRowShape provides shape) { content() }
}

/**
 * Registers this screen's gamepad handlers under a per-instance token so disposing a stale screen cannot clear a newer one.
 * Handlers mutate in place via [SideEffect] to avoid re-registering on every recomposition.
 */
@Composable
fun RegisterGamepadActions(
    enabled: Boolean = true,
    hasSearch: Boolean = false,
    isSearchOpen: Boolean = false,
    onSearchToggle: (() -> Unit)? = null,
    onSearchClose: (() -> Unit)? = null,
    hasTopAction: Boolean = false,
    isTopActionOpen: Boolean = false,
    onTopAction: (() -> Unit)? = null,
    onCloseOverlay: (() -> Boolean)? = null,
    onBack: (() -> Boolean)? = null,
    scrollState: LazyListState? = null,
    columnScrollState: ScrollState? = null,
    onScrollDelta: ((Float) -> Unit)? = null,
) {
    val token = remember { Any() }
    val holder = remember { GamepadShortcuts.Actions() }

    SideEffect {
        holder.hasSearch = hasSearch
        holder.isSearchOpen = isSearchOpen
        holder.onSearchToggle = onSearchToggle
        holder.onSearchClose = onSearchClose
        holder.hasTopAction = hasTopAction
        holder.isTopActionOpen = isTopActionOpen
        holder.onTopAction = onTopAction
        holder.onCloseOverlay = onCloseOverlay
        holder.onBack = onBack
        holder.scrollState = scrollState
        holder.shiftableScrollState = columnScrollState
        holder.onScrollDelta = onScrollDelta
    }

    DisposableEffect(token, enabled) {
        if (enabled) GamepadShortcuts.register(token, holder)
        else GamepadShortcuts.unregister(token)
        onDispose { GamepadShortcuts.unregister(token) }
    }
}

/** Registers a list for right-stick scrolling; pass `scrollState` to [RegisterGamepadActions] instead if the screen also uses shortcuts. */
@Composable
fun GamepadStickScrollEffect(
    listState: LazyListState,
    deadzone: Float = GamepadStickScroll.DEADZONE,
    speedPxPerSecond: Float = 2200f,
    onScrollDelta: ((Float) -> Unit)? = null,
) {
    val token = remember(listState) { Any() }
    val holder = remember(listState) { GamepadShortcuts.Actions() }

    SideEffect {
        holder.scrollState = listState
        holder.onScrollDelta = onScrollDelta
        holder.scrollDeadzone = deadzone
        holder.scrollSpeedPxPerSecond = speedPxPerSecond
        GamepadShortcuts.register(token, holder)
    }

    DisposableEffect(token) {
        onDispose { GamepadShortcuts.unregister(token) }
    }
}
