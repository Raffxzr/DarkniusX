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

package zr.darkniusx

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.content.SharedPreferences
import android.hardware.display.DisplayManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.compose.BackHandler
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.interaction.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.zIndex
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import zr.darkniusx.NavItem
import zr.darkniusx.ui.component.NAV_DOCK_CLEARANCE
import androidx.core.content.FileProvider
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.*
import androidx.navigation.navArgument
import androidx.tracing.Trace
import com.topjohnwu.superuser.Shell
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.material3.Material3
import dev.chrisbanes.haze.blur.hazeBlur
import dev.chrisbanes.haze.hazeSource
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.Job
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.ui.component.*
import zr.darkniusx.ui.gamespace.GAME_SPACE_MODE_KEY
import zr.darkniusx.ui.gamespace.ZXGameSpaceHandoff
import zr.darkniusx.ui.gamespace.isGameSpaceLauncherEnabled
import zr.darkniusx.ui.gamespace.isHandoffDone
import zr.darkniusx.ui.gamespace.setHandoffDone
import zr.darkniusx.ui.gamespace.launchGameSpaceDirectly
import zr.darkniusx.ui.component.GamepadAction
import zr.darkniusx.ui.component.GamepadInput
import zr.darkniusx.ui.component.GamepadKeymap
import zr.darkniusx.ui.mainscreens.*
import zr.darkniusx.ui.navigation.safePopBackStack
import zr.darkniusx.ui.screens.ToolsScreen
import zr.darkniusx.ui.screens.tools.AppManagerScreen
import zr.darkniusx.ui.screens.tools.FlushScreen
import zr.darkniusx.ui.screens.tools.LodScreen
import zr.darkniusx.ui.screens.tools.MaintenanceScreen
import zr.darkniusx.ui.screens.tools.SpoofScreen
import zr.darkniusx.ui.screens.tools.ThermalKillerScreen
import zr.darkniusx.ui.subscreens.*
import zr.darkniusx.ui.theme.AZenithTheme
import zr.darkniusx.ui.util.*
import zr.darkniusx.ui.theme.NavLabelMode
import zr.darkniusx.ui.theme.NavStyle
import zr.darkniusx.ui.theme.currentPersonalization
import zr.darkniusx.ui.viewmodel.SearchTab
import androidx.compose.ui.graphics.RectangleShape


class MainActivity : ComponentActivity() {
    private var isStandingByForGameSpace by mutableStateOf(false)
    private var lastDisplayRotation: Int = -1
    private var isAppDarkTheme: Boolean? = null

    fun updateAppDarkTheme(dark: Boolean) {
        isAppDarkTheme = dark
    }

    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) = Unit
        override fun onDisplayRemoved(displayId: Int) = Unit
        override fun onDisplayChanged(displayId: Int) {
            val rot = currentDisplayRotation()
            if (rot != lastDisplayRotation) {
                lastDisplayRotation = rot
                applyTransparentSystemBars()
                window.decorView.post { applyTransparentSystemBars() }
            }
        }
    }

    private fun currentDisplayRotation(): Int =
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
            display?.rotation ?: -1
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.rotation
        }

    private fun applyTransparentSystemBars() {
        val isDark = isAppDarkTheme
            ?: ((resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES)
        val barStyle = if (isDark) {
            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        } else {
            SystemBarStyle.light(
                android.graphics.Color.TRANSPARENT,
                android.graphics.Color.TRANSPARENT
            )
        }
        enableEdgeToEdge(
            statusBarStyle = barStyle,
            navigationBarStyle = barStyle
        )
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
            @Suppress("DEPRECATION")
            window.isStatusBarContrastEnforced = false
        }
        @Suppress("DEPRECATION")
        window.navigationBarColor = android.graphics.Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.statusBarColor = android.graphics.Color.TRANSPARENT
    }

    override fun onStart() {
        super.onStart()
        lastDisplayRotation = currentDisplayRotation()
        val dm = getSystemService(Context.DISPLAY_SERVICE) as? DisplayManager
        dm?.registerDisplayListener(displayListener, Handler(Looper.getMainLooper()))
    }

    override fun onStop() {
        val dm = getSystemService(Context.DISPLAY_SERVICE) as? DisplayManager
        dm?.unregisterDisplayListener(displayListener)
        super.onStop()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        lastDisplayRotation = currentDisplayRotation()
        applyTransparentSystemBars()
        window.decorView.post { applyTransparentSystemBars() }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyTransparentSystemBars()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.S) {
            splashScreen.setOnExitAnimationListener { splashView ->
                splashView.animate()
                    .alpha(0f)
                    .setDuration(180L)
                    .setInterpolator(android.view.animation.DecelerateInterpolator())
                    .withEndAction { splashView.remove() }
                    .start()
            }
        }
        applyTransparentSystemBars()

        wireGamepadDirectionRepeat()

        // Chinese forks reset app-ops on boot (app list, overlay), so re-assert them every launch.
        lifecycleScope.launch(Dispatchers.IO) {
            RootUtils.ensurePackageVisibility()
        }

        if (savedInstanceState != null) {
            isStandingByForGameSpace = savedInstanceState.getBoolean("is_standing_by_gamespace", false)
        }
        
        val fromTileType = if (intent.action == "android.service.quicksettings.action.QS_TILE_PREFERENCES") {
            val component = if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(Intent.EXTRA_COMPONENT_NAME, android.content.ComponentName::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_COMPONENT_NAME)
            }
            
            when (component?.className) {
                "zr.darkniusx.TileService.BypassChgTileService" -> "bypass"
                "zr.darkniusx.TileService.ProfileTileService" -> "profile"
                "zr.darkniusx.TileService.RamFlushTileService" -> "ram_flush"
                else -> null
            }
        } else null

        val shouldAutoLaunchGameSpace = false

        if (zr.darkniusx.ui.sidepanel.ZXSidePanelService.isForceSidepanelEnabled() &&
            !zr.darkniusx.ui.sidepanel.ZXSidePanelService.isServiceActive
        ) {
            zr.darkniusx.ui.sidepanel.ZXSidePanelService.show(this)
        }

        setContent {
            AZenithTheme {
                val context = LocalContext.current
                val settings = remember {
                    context.getSharedPreferences("settings", Context.MODE_PRIVATE)
                }
                var gameSpaceOn by remember {
                    mutableStateOf(false)
                }

                // Observe live changes so toggling Game Space in Settings arrives while on screen.
                DisposableEffect(settings) {
                    val listener = SharedPreferences.OnSharedPreferenceChangeListener { prefs, key ->
                        if (key == GAME_SPACE_MODE_KEY) {
                            gameSpaceOn = false
                        }
                    }
                    settings.registerOnSharedPreferenceChangeListener(listener)
                    onDispose { settings.unregisterOnSharedPreferenceChangeListener(listener) }
                }

                if (!isStandingByForGameSpace) {
                    Box(modifier = Modifier.fillMaxSize()) {
                        MainScreen(fromTileType)
                        ZXGameSpaceHandoff(armed = false)
                    }
                } else {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(MaterialTheme.colorScheme.surface)
                    )
                }
            }
        }
    }

    /** Route synthesized direction keys through this window's view hierarchy. */
    private fun wireGamepadDirectionRepeat() {
        GamepadDirectionRepeat.sendKey = { code, action, repeat ->
            val now = android.os.SystemClock.uptimeMillis()
            super@MainActivity.dispatchKeyEvent(KeyEvent(now, now, action, code, repeat))
        }
    }

    override fun onResume() {
        super.onResume()
        // GameSpace is a separate Activity that rebinds sendKey to its own window;
        // take it back when the manager comes to the foreground again.
        wireGamepadDirectionRepeat()
        zr.darkniusx.ui.sidepanel.ZXSidePanelService.hide(this)
        if (isStandingByForGameSpace) {
            isStandingByForGameSpace = false
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (GamepadKeymap.map(event.keyCode) != GamepadAction.NONE) {
            GamepadInput.onDpadKey()
        }
        // Route physical D-pad through GamepadDirectionRepeat to match hat/stick navigation.
        // Swallow OS repeats so GamepadDirectionRepeat drives accelerated repeat timing.
        val code = event.keyCode
        if (code == KeyEvent.KEYCODE_DPAD_UP || code == KeyEvent.KEYCODE_DPAD_DOWN ||
            code == KeyEvent.KEYCODE_DPAD_LEFT || code == KeyEvent.KEYCODE_DPAD_RIGHT
        ) {
            when (event.action) {
                KeyEvent.ACTION_DOWN -> GamepadDirectionRepeat.onDirectionDown(code)
                KeyEvent.ACTION_UP -> GamepadDirectionRepeat.releaseIf(code)
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    /** Maps an analogue axis pair to its dominant D-pad keycode (shared by hat and left stick). */
    private fun axisDirection(x: Float, y: Float): Int? {
        val threshold = 0.5f
        if (abs(x) <= threshold && abs(y) <= threshold) return null
        return if (abs(x) >= abs(y)) {
            if (x < 0f) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT
        } else {
            if (y < 0f) KeyEvent.KEYCODE_DPAD_UP else KeyEvent.KEYCODE_DPAD_DOWN
        }
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        val source = event.source
        val isJoystick = source and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
        val isGamepad = source and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD
        if (event.action == MotionEvent.ACTION_MOVE && (isJoystick || isGamepad)) {
            // Hat axes take priority over stick input.
            val hatDir = axisDirection(
                event.getAxisValue(MotionEvent.AXIS_HAT_X),
                event.getAxisValue(MotionEvent.AXIS_HAT_Y)
            )
            if (hatDir != null) {
                GamepadInput.onDpadKey()
                GamepadDirectionRepeat.onDirectionDown(hatDir)
                return true
            }

            // Right stick vertical scroll.
            val rz = event.getAxisValue(MotionEvent.AXIS_RZ)
            val ry = event.getAxisValue(MotionEvent.AXIS_RY)
            val vertical = if (abs(rz) >= abs(ry)) rz else ry
            GamepadStickScroll.onAxisY(vertical)

            val stickDir = axisDirection(
                event.getAxisValue(MotionEvent.AXIS_X),
                event.getAxisValue(MotionEvent.AXIS_Y)
            )
            if (stickDir != null) {
                GamepadInput.onDpadKey()
                GamepadDirectionRepeat.onDirectionDown(stickDir)
            } else {
                GamepadDirectionRepeat.release()
            }

            if (abs(vertical) > GamepadStickScroll.DEADZONE) {
                GamepadInput.onDpadKey()
            }
            return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    override fun onPause() {
        super.onPause()
        // Clear any held stick deflection so backgrounding does not leave scrolling stuck.
        GamepadStickScroll.reset()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        val fromTile = intent.action == "android.service.quicksettings.action.QS_TILE_PREFERENCES"
        if (!fromTile && isGameSpaceLauncherEnabled(this)) {
            // Auto-launch is intentionally disabled.
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("is_standing_by_gamespace", isStandingByForGameSpace)
    }

    override fun onDestroy() {
        super.onDestroy()
        if (isFinishing) {
            setHandoffDone(false)
        }
    }
}

val ExpressiveShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(20.dp),
    large = RoundedCornerShape(28.dp),
    extraLarge = RoundedCornerShape(32.dp)
)

// MD3 emphasized easing curves missing from Compose's built-in easings.
private val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)
private val EmphasizedAccelerate = CubicBezierEasing(0.3f, 0f, 0.8f, 0.15f)
private val Emphasized = CubicBezierEasing(0.2f, 0f, 0f, 1f)

/**
 * Smoothly scrolls across any page distance without triggering Foundation PagerState's
 * built-in 2-page teleport optimization on jumps of 3+ tabs.
 */
private suspend fun PagerState.animateScrollToPageContinuous(
    targetPage: Int,
    durationMillis: Int,
    easing: Easing = Emphasized
) {
    val clampedTarget = targetPage.coerceIn(0, (pageCount - 1).coerceAtLeast(0))
    val pageSpanPx = (layoutInfo.pageSize + layoutInfo.pageSpacing).toFloat()
    if (pageSpanPx <= 0f) {
        animateScrollToPage(
            page = clampedTarget,
            animationSpec = tween(durationMillis = durationMillis, easing = easing)
        )
        return
    }

    val startPagePosition = currentPage + currentPageOffsetFraction
    val totalDistancePx = (clampedTarget - startPagePosition) * pageSpanPx
    if (abs(totalDistancePx) < 0.5f) {
        scrollToPage(clampedTarget)
        return
    }

    var previous = 0f
    scroll(MutatePriority.UserInput) {
        animate(
            initialValue = 0f,
            targetValue = totalDistancePx,
            animationSpec = tween(durationMillis = durationMillis, easing = easing)
        ) { current, _ ->
            val delta = current - previous
            previous += scrollBy(delta)
        }
    }
    scrollToPage(clampedTarget)
}

data class NavItem(
    val route: String,
    val labelRes: Int,
    val icon: ImageVector,
    val gradientColors: List<Color> = listOf(Color.Transparent, Color.Transparent)
)

// Hoisted to file level so NavPill's default argument and BottomNavBar share one spec.
private val NAV_PILL_SPEC: FiniteAnimationSpec<Color> =
    androidx.compose.material3.MotionScheme.Companion.expressive().defaultEffectsSpec()
private val NAV_PILL_PROGRESS_SPEC: FiniteAnimationSpec<Float> =
    androidx.compose.animation.core.tween(
        durationMillis = 320,
        easing = androidx.compose.animation.core.CubicBezierEasing(0.2f, 0f, 0f, 1f)
    )



@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(fromTileType: String? = null) {
    val navController = rememberNavController()
    val context = LocalContext.current
    val settingsPrefs = remember { context.getSharedPreferences("settings", Context.MODE_PRIVATE) }
    var useScrollAnimation by remember { mutableStateOf(settingsPrefs.getBoolean("use_scroll_animation", true)) }
    
    val pagerRoutes = remember { listOf("home", "applist", "tools", "tweaks", "settings") }
    val pagerState = rememberPagerState(initialPage = 0) { pagerRoutes.size }
    
    val bottomBarRoutes = remember { setOf("main") }
    var showExitConfirm by remember { androidx.compose.runtime.mutableStateOf(false) }

    LaunchedEffect(fromTileType) {
        val rootNav = "main"
        when (fromTileType) {
            "bypass" -> {
                navController.navigate("bypasschg") {
                    popUpTo(rootNav) { saveState = true }
                    launchSingleTop = true
                    restoreState = true
                }
            }
            "profile" -> {
                navController.navigate(rootNav) {
                    popUpTo(rootNav) { saveState = true }
                    launchSingleTop = true
                    restoreState = true
                }
            }
            "ram_flush" -> {
                navController.navigate("tools/flush") {
                    popUpTo(rootNav) { saveState = true }
                    launchSingleTop = true
                    restoreState = true
                }
            }
        }
    }
     
    val navBackStackEntry by navController.currentBackStackEntryAsState()
    val rawRoute = navBackStackEntry?.destination?.route
    val isOnMainPager = rawRoute == "main"
    
    // Tracked separately from pagerState so taps update the highlight immediately
    // instead of lagging behind settledPage or flipping at the currentPage midpoint.
    val highlightRoute = rememberSaveable { mutableStateOf("home") }

    // Non-null during tap-driven jumps so the pill skips intermediate pages.
    // Stays null on manual swipes so the pill follows drag offset.
    var navSelectionPage by remember { mutableStateOf<Int?>(null) }
    val navSwitchJob = remember { mutableStateOf<Job?>(null) }
    val navSwitchGeneration = remember { mutableIntStateOf(0) }

    // Source/target pages for direct cross-fade jumps when scroll animation is off (-1 = inactive).
    val directFromPage = remember { mutableIntStateOf(-1) }
    val directToPage = remember { mutableIntStateOf(-1) }
    val directPageProgress = remember { Animatable(0f) }

    val currentRoute = if (isOnMainPager) {
        // Use targetPage during swipes so the highlight updates immediately without waiting for settledPage.
        // Avoid reading currentPageOffsetFraction here so frame-by-frame drags don't recompose this screen.
        val tappedPage = navSelectionPage
        if (tappedPage != null) {
            highlightRoute.value = pagerRoutes[tappedPage]
        } else if (!pagerState.isScrollInProgress) {
            highlightRoute.value = pagerRoutes[pagerState.settledPage]
        } else {
            highlightRoute.value = pagerRoutes[pagerState.targetPage]
        }
        highlightRoute.value
    } else {
        highlightRoute.value
    }

    val coroutineScope = rememberCoroutineScope()


    val configuration = LocalConfiguration.current
    val isLandscape = configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
    val appPrefs = remember { context.getSharedPreferences("app_prefs", Context.MODE_PRIVATE) }

    val hasCompletedGetStarted = remember {
        appPrefs.getBoolean("has_completed_get_started", false)
    }
    
    LaunchedEffect(Unit) {
        WallpaperCache.init(context)
    }
    
    var isBlurEnabled by remember { mutableStateOf(settingsPrefs.getBoolean("expressive_blur_ui", false)) }
    val hazeState = remember { HazeState() }
    var rootStatus by remember { mutableStateOf(false) }
    var moduleInstalled by remember { mutableStateOf(false) }

    val navItems = remember { DARKNIUSX_NAV_ITEMS }
    
    val pendingReboot by RebootManager.pendingReboot.collectAsState()

    val refreshPrefs = {
        val newBlur = settingsPrefs.getBoolean("expressive_blur_ui", false)
        if (isBlurEnabled != newBlur) isBlurEnabled = newBlur
        val newScroll = settingsPrefs.getBoolean("use_scroll_animation", true)
        if (useScrollAnimation != newScroll) useScrollAnimation = newScroll
    }

    // Apply blur and scroll preference changes immediately instead of waiting for the 2s poll loop.
    DisposableEffect(settingsPrefs) {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { prefs, key ->
            when (key) {
                "expressive_blur_ui" -> {
                    val newBlur = prefs.getBoolean("expressive_blur_ui", false)
                    if (isBlurEnabled != newBlur) isBlurEnabled = newBlur
                }
                "use_scroll_animation" -> {
                    val newScroll = prefs.getBoolean("use_scroll_animation", true)
                    if (useScrollAnimation != newScroll) useScrollAnimation = newScroll
                }
            }
        }
        settingsPrefs.registerOnSharedPreferenceChangeListener(listener)
        onDispose {
            settingsPrefs.unregisterOnSharedPreferenceChangeListener(listener)
        }
    }

    // Poll root and module status on IO so su fork/prompt latency never blocks composition or tab switches.
    LaunchedEffect(Unit) {
        refreshPrefs()
        while (true) {
            withContext(Dispatchers.IO) {
                rootStatus = RootUtils.requestRootAccess()
                moduleInstalled = RootUtils.isModuleInstalled()
            }
            refreshPrefs()
            delay(2000)
        }
    }
    
    val installingDialog = rememberInstallingDialog()
    val updateDialog = rememberConfirmDialog(
        onConfirm = {
            coroutineScope.launch {
                installingDialog.withInstalling {
                    val result = kotlinx.coroutines.withContext(Dispatchers.IO) {
                        Shell.cmd(
                            "cp /data/adb/modules/DarkniusX/DarkniusX.apk /data/local/tmp/DarkniusX_tmp.apk",
                            "sleep 5 && pm install -r /data/local/tmp/DarkniusX_tmp.apk",
                            "rm -f /data/local/tmp/DarkniusX_tmp.apk"
                        ).exec()
                    }
                    if (result.isSuccess) {
                        Toast.makeText(context, context.getString(R.string.toast_update_success), Toast.LENGTH_SHORT).show()
                    } else {
                        val errorLog = result.out.joinToString("\n").ifEmpty { context.getString(R.string.status_unknown) }
                        Toast.makeText(context, context.getString(R.string.toast_install_fail, errorLog), Toast.LENGTH_LONG).show()
                    }
                }
            }
        }
    )

    val rebootDialog = rememberConfirmDialog(
        onConfirm = {
            Shell.cmd("svc power reboot || reboot").submit()
        }
    )

    
    LaunchedEffect(rootStatus) {
        if (rootStatus) {
            RebootManager.refreshModuleFlag()
            val moduleVC = RootUtils.getModuleVersionCode()
            val appVC = if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.P) {
                context.packageManager.getPackageInfo(context.packageName, 0).longVersionCode.toInt()
            } else {
                @Suppress("DEPRECATION")
                context.packageManager.getPackageInfo(context.packageName, 0).versionCode
            }

            if (appVC < moduleVC && RootUtils.isUpdateApkAvailable()) {
                updateDialog.showConfirm(
                    title = context.getString(R.string.dialog_update_available_title),
                    content = context.getString(R.string.dialog_update_available_content, appVC, moduleVC),
                    confirm = context.getString(R.string.dialog_update_available_confirm),
                    dismiss = context.getString(R.string.dialog_update_available_dismiss)
                )
            }

            if (RootUtils.isModuleUpdatePendingReboot()) {
                rebootDialog.showConfirm(
                    title = context.getString(R.string.dialog_module_update_title),
                    content = context.getString(R.string.dialog_module_update_content),
                    confirm = context.getString(R.string.dialog_module_update_confirm),
                    dismiss = context.getString(R.string.dialog_module_update_dismiss)
                )
            }
        }
    }
    
    val isFabVisible = remember { mutableStateOf(true) }
    val nestedScrollConnection = remember {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput) {
                    if (available.y < -10f) isFabVisible.value = false
                    else if (available.y > 10f) isFabVisible.value = true
                }
                return Offset.Zero
            }
        }
    }

   
    val activeDialogCount = androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(0) }
    CompositionLocalProvider(
        LocalAppHazeState provides hazeState,
        zr.darkniusx.ui.component.LocalAppBlurEnabled provides isBlurEnabled,
        zr.darkniusx.ui.component.LocalActiveDialogCount provides activeDialogCount
    ) {
        RootDialogsProvider {
            val isAnyDialogOpen = zr.darkniusx.ui.component.LocalActiveDialogCount.current.value > 0 || installingDialog.isShown || updateDialog.isShown || rebootDialog.isShown

            GamepadShortcuts.isOnMainPager = isOnMainPager
            GamepadShortcuts.pageCount = pagerRoutes.size
            GamepadShortcuts.pageIndex = pagerState.currentPage
            val targetCurrentPage = if (isOnMainPager) pagerState.currentPage else -1
            if (GamepadFocusNav.currentPage != targetCurrentPage) {
                android.util.Log.d("PAD", "pageChange current=${GamepadFocusNav.currentPage} target=$targetCurrentPage")
                GamepadFocusNav.currentPage = targetCurrentPage
            }
            LaunchedEffect(isOnMainPager) {
                if (isOnMainPager && GamepadInput.dpadMode) {
                    delay(200)
                    GamepadFocusNav.restoreFocus()
                }
            }

            androidx.activity.compose.BackHandler(enabled = isOnMainPager && !isAnyDialogOpen) {
                if (showExitConfirm) {
                    showExitConfirm = false
                } else if (pagerState.currentPage != 0) {
                    val dist = pagerState.currentPage
                    val duration = (360 + (dist - 1).coerceAtLeast(0) * 60).coerceAtMost(540)
                    coroutineScope.launch {
                        pagerState.animateScrollToPageContinuous(0, durationMillis = duration)
                    }
                } else {
                    showExitConfirm = true
                }
            }
            GamepadFocusRoot(modifier = Modifier.fillMaxSize()) {
                NavHost(
                    navController = navController,
                    startDestination = if (hasCompletedGetStarted) "main" else "get_started",
                    
                    modifier = Modifier
                        .fillMaxSize()
                        // Attach hazeSource on NavHost so subscreen transitions don't detach it mid-animation.
                        // Haze 2 skips layer capture when no consumer is active, so idle cost is zero.
                        .hazeSource(hazeState)
                        .background(MaterialTheme.colorScheme.surface)
                        .nestedScroll(nestedScrollConnection),
                    enterTransition = { zr.darkniusx.ui.navigation.enterTransition() },
                    exitTransition = { zr.darkniusx.ui.navigation.exitTransition() },
                    popEnterTransition = { zr.darkniusx.ui.navigation.popEnterTransition() },
                    popExitTransition = { zr.darkniusx.ui.navigation.popExitTransition() }
                ) {
                    composable("get_started") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            GetStartedScreen(navController) {
                            navController.navigate("main") {
                                popUpTo("get_started") { inclusive = true }
                                launchSingleTop = true
                            }
                        }
                        }
                    }
                    
                    composable("main") {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                        ) {
                            zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this@composable) {

                                Box(
                                    modifier = Modifier.fillMaxSize()
                                ) {
                            HorizontalPager(
                                state = pagerState,
                                // Per-tab HazeStates below isolate TopAppBar blurs; outer nav chrome samples NavHost.
                                modifier = Modifier.fillMaxSize(),
                                // Prefetch all adjacent pages for long jumps.
                                beyondViewportPageCount = 4
                            ) { page ->
                            val pageOffset = (pagerState.currentPage - page) + pagerState.currentPageOffsetFraction
                            val absOffset = kotlin.math.abs(pageOffset)

                            // For direct cross-fade jumps, draw only source and destination to hide intermediate pages.
                            val directFrom = directFromPage.intValue
                            val directTo = directToPage.intValue
                            val directProgress = directPageProgress.value
                            val directSource = directFrom >= 0 && page == directFrom
                            val directTarget = directFrom >= 0 && page == directTo
                            val directZIndex = when {
                                directSource -> if (directProgress < 0.5f) 1f else 0f
                                directTarget -> if (directProgress >= 0.5f) 1f else 0f
                                else -> if (absOffset < 0.5f) 1f else 0f
                            }

                            val pageModifier = if (!useScrollAnimation) {
                                Modifier.graphicsLayer {
                                    when {
                                        directSource -> {
                                            // Pull the source page back onto the viewport from its offscreen pager slot during fade-out.
                                            translationX = (directTo - directFrom) * size.width
                                            alpha = 1f - directProgress
                                            val scale = 1f - (directProgress * 0.05f)
                                            scaleX = scale
                                            scaleY = scale
                                        }
                                        directTarget -> {
                                            alpha = directProgress
                                            val scale = 1f - ((1f - directProgress) * 0.05f)
                                            scaleX = scale
                                            scaleY = scale
                                        }
                                        directFrom >= 0 -> {
                                            alpha = 0f
                                        }
                                        absOffset < 1f -> {
                                            translationX = pageOffset * size.width
                                            alpha = 1f - absOffset
                                            val scale = 1f - (absOffset * 0.05f)
                                            scaleX = scale
                                            scaleY = scale
                                        }
                                        else -> {
                                            alpha = 0f
                                        }
                                    }
                                }.zIndex(directZIndex)
                            } else {
                                Modifier
                            }

                            Box(
                                modifier = pageModifier
                                    .fillMaxSize()
                                    .focusGroup()
                                    // Keep offscreen composed pages out of D-pad focus search.
                                    .focusProperties { canFocus = page == pagerState.currentPage }
                            ) {
                                val tabHazeState = remember { HazeState() }
                                when (pagerRoutes[page]) {
                                    "home" -> zr.darkniusx.ui.component.CurrentPagerPage(page == pagerState.currentPage) {
                                        CompositionLocalProvider(
                                            LocalAppHazeState provides tabHazeState,
                                            zr.darkniusx.ui.component.LocalPagerPageIndex provides page,
                                            zr.darkniusx.ui.component.LocalMainPagerActive provides isOnMainPager
                                        ) { HomeScreen() }
                                    }
                                    "applist" -> zr.darkniusx.ui.component.CurrentPagerPage(page == pagerState.currentPage) {
                                        CompositionLocalProvider(
                                            LocalAppHazeState provides tabHazeState,
                                            zr.darkniusx.ui.component.LocalPagerPageIndex provides page,
                                            zr.darkniusx.ui.component.LocalMainPagerActive provides isOnMainPager
                                        ) { ApplistScreen(navController) }
                                    }
                                    "tools" -> zr.darkniusx.ui.component.CurrentPagerPage(page == pagerState.currentPage) {
                                        CompositionLocalProvider(
                                            LocalAppHazeState provides tabHazeState,
                                            zr.darkniusx.ui.component.LocalPagerPageIndex provides page,
                                            zr.darkniusx.ui.component.LocalMainPagerActive provides isOnMainPager
                                        ) { ToolsScreen(navController) }
                                    }
                                    "tweaks" -> zr.darkniusx.ui.component.CurrentPagerPage(page == pagerState.currentPage) {
                                        CompositionLocalProvider(
                                            LocalAppHazeState provides tabHazeState,
                                            zr.darkniusx.ui.component.LocalPagerPageIndex provides page,
                                            zr.darkniusx.ui.component.LocalMainPagerActive provides isOnMainPager
                                        ) { TweakScreen(navController) }
                                    }
                                    "settings" -> zr.darkniusx.ui.component.CurrentPagerPage(page == pagerState.currentPage) {
                                        CompositionLocalProvider(
                                            LocalAppHazeState provides tabHazeState,
                                            zr.darkniusx.ui.component.LocalPagerPageIndex provides page,
                                            zr.darkniusx.ui.component.LocalMainPagerActive provides isOnMainPager
                                        ) { SettingsScreen(navController) }
                                    }
                                }
                            }
                            
                        }
                        

                                }
                            }
                        }
                    }

                    // Subscreens
                    composable("color_palette") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            ColorPaletteScreen(navController)
                        }
                    }
                    composable("colorscheme") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            ColorSchemeSettings(navController)
                        }
                    }
                    composable("FasScreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            FasScreen(navController)
                        }
                    }
                    composable("bypasschg") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            BypassChargeScreen(navController)
                        }
                    }
                    composable("bypasschg_check") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            BypassChargeCheckScreen(navController)
                        }
                    }
                    composable("preferenced") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            PreferenceTweakScreen(navController)
                        }
                    }
                    composable("aboutscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            AboutScreen(navController)
                        }
                    }
                    composable("experimentalscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            ExperimentalScreen(navController)
                        }
                    }
                    composable("sidepanelscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            SidepanelScreen(navController)
                        }
                    }
                    composable("fpstelemetryscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            FpsTelemetryScreen(navController)
                        }
                    }
                    composable(
                        route = "fpstelemetry_detail/{fileBase}",
                        arguments = listOf(navArgument("fileBase") { type = NavType.StringType })
                    ) { backStackEntry ->
                        val encoded = backStackEntry.arguments?.getString("fileBase").orEmpty()
                        val fileBase = android.net.Uri.decode(encoded)
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            FpsTelemetryDetailScreen(navController, fileBase)
                        }
                    }
                    // Shared search route scoped by tab so Tweaks and Settings searches stay isolated.
                    composable(
                        route = "searchscreen/{tab}",
                        arguments = listOf(navArgument("tab") { type = NavType.StringType })
                    ) { backStackEntry ->
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            SearchScreen(
                                navController = navController,
                                tab = SearchTab.ofRoute(backStackEntry.arguments?.getString("tab")),
                                onOpenPagerPage = { route ->
                                    navController.popBackStack("main", inclusive = false)
                                    val page = pagerRoutes.indexOf(route)
                                    if (page >= 0) {
                                        val dist = abs(page - pagerState.currentPage)
                                        val duration = (360 + (dist - 1).coerceAtLeast(0) * 60).coerceAtMost(540)
                                        coroutineScope.launch {
                                            pagerState.animateScrollToPageContinuous(page, durationMillis = duration)
                                        }
                                        highlightRoute.value = route
                                    }
                                }
                            )
                        }
                    }
                    composable("licensescreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            LicensesScreen(navController)
                        }
                    }
                    composable("librariesscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            LibrariesScreen(navController)
                        }
                    }
                    composable("fpsgoscreen") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            FpsGoSettings(navController)
                        }
                    }
                    composable("governorsettings") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            GovSettings(navController)
                        }
                    }
                    composable(
                        route = "app_settings/{pkg}",
                        arguments = listOf(navArgument("pkg") { type = NavType.StringType })
                    ) { backStackEntry ->
                        val pkg = backStackEntry.arguments?.getString("pkg")
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            AppSettingsScreen(navController, pkg)
                        }
                    }
                    composable("tools/lod") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            LodScreen(navController)
                        }
                    }
                    composable("tools/flush") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            FlushScreen(navController)
                        }
                    }
                    composable(
                        route = "tools/maintenance?section={section}",
                        arguments = listOf(
                            navArgument("section") {
                                type = NavType.StringType
                                nullable = true
                                defaultValue = null
                            }
                        )
                    ) { backStackEntry ->
                        val section = backStackEntry.arguments?.getString("section")
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            MaintenanceScreen(navController, section)
                        }
                    }
                    composable("tools/apps") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            AppManagerScreen(navController)
                        }
                    }
                    composable("tools/spoof") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            SpoofScreen(navController)
                        }
                    }
                    composable("tools/thermal") {
                        zr.darkniusx.ui.component.ScreenWrapper(navController = navController, animatedVisibilityScope = this) {
                            ThermalKillerScreen(navController)
                        }
                    }
                }
                
                // Delay navbar reveal until Haze completes initial source capture to avoid an unblurred flash.
                var navBarRevealGateOpen by androidx.compose.runtime.remember {
                    androidx.compose.runtime.mutableStateOf(false)
                }
                LaunchedEffect(Unit) {
                    withFrameNanos { }
                    withFrameNanos { }
                    delay(160)
                    navBarRevealGateOpen = true
                }

                val shouldShowNavBar = rawRoute in bottomBarRoutes
                val navBarVisibilityProgressState = androidx.compose.animation.core.animateFloatAsState(
                    targetValue = if (shouldShowNavBar && navBarRevealGateOpen) 1f else 0f,
                    animationSpec = androidx.compose.material3.MotionScheme.Companion.expressive()
                        .defaultSpatialSpec(),
                    label = "NavBarVisibilityProgress"
                )

                val onNavSelected: (String) -> Unit = { route ->
                    val targetIndex = pagerRoutes.indexOf(route)
                    if (isOnMainPager) {
                        if (
                            pagerState.currentPage != targetIndex ||
                            pagerState.isScrollInProgress ||
                            navSelectionPage != null
                        ) {
                            navSelectionPage = targetIndex
                            navSwitchJob.value?.cancel()
                            val generation = ++navSwitchGeneration.intValue
                            navSwitchJob.value = coroutineScope.launch {
                                Trace.beginSection("DarkniusX:tabScrollTo")
                                try {
                                    // Clear any interrupted direct cross-fade before starting the new transition.
                                    directFromPage.intValue = -1
                                    directToPage.intValue = -1
                                    val fromIndex = pagerState.currentPage
                                    val distance = kotlin.math.abs(targetIndex - fromIndex)
                                    val useDirectNavbarMotion = distance > 1
                                    if (!useScrollAnimation && distance > 1) {
                                        // Snap pager to target first, then cross-fade source and destination directly.
                                        directFromPage.intValue = fromIndex
                                        directToPage.intValue = targetIndex
                                        directPageProgress.snapTo(0f)
                                        pagerState.scrollToPage(targetIndex)
                                        directPageProgress.animateTo(
                                            targetValue = 1f,
                                            animationSpec = androidx.compose.animation.core.tween(
                                                durationMillis = 320,
                                                easing = androidx.compose.animation.core.CubicBezierEasing(0.2f, 0f, 0f, 1f)
                                            )
                                        )
                                    } else {
                                        val duration = (380 + (distance - 1).coerceAtLeast(0) * 55).coerceAtMost(545)
                                        pagerState.animateScrollToPageContinuous(
                                            targetPage = targetIndex,
                                            durationMillis = duration
                                        )
                                    }
                                } finally {
                                    if (navSwitchGeneration.intValue == generation) {
                                        directFromPage.intValue = -1
                                        directToPage.intValue = -1
                                        if (navSelectionPage == targetIndex) {
                                            navSelectionPage = null
                                        }
                                        navSwitchJob.value = null
                                    }
                                    Trace.endSection()
                                }
                            }
                        }
                    } else {
                        navController.navigate("main") {
                            popUpTo(navController.graph.startDestinationId) { saveState = true }
                            launchSingleTop = true
                            restoreState = true
                        }
                        coroutineScope.launch {
                            pagerState.scrollToPage(targetIndex)
                        }
                    }
                    highlightRoute.value = route
                }

                // Bind L1/R1 page switching on the main pager and focus the new page's entry row.
                DisposableEffect(isOnMainPager, pagerState, pagerRoutes) {
                    if (isOnMainPager) {
                        GamepadShortcuts.onPageTarget = { rawTarget ->
                            val target = rawTarget.coerceIn(0, pagerRoutes.lastIndex)
                            if (target != pagerState.currentPage || pagerState.isScrollInProgress) {
                                onNavSelected(pagerRoutes[target])
                                coroutineScope.launch {
                                    snapshotFlow {
                                        pagerState.settledPage to pagerState.isScrollInProgress
                                    }.first { (settled, scrolling) -> !scrolling && settled == target }
                                    withFrameNanos { }
                                    GamepadFocusNav.requestPageEntry(target)
                                }
                            } else {
                                coroutineScope.launch {
                                    withFrameNanos { }
                                    GamepadFocusNav.requestPageEntry(target)
                                }
                            }
                        }
                    } else {
                        GamepadShortcuts.onPageTarget = null
                    }

                    // Pop subscreens on Circle; intentionally no-op on the main pager so Circle never exits the app.
                    GamepadShortcuts.onGlobalBack = {
                        if (!isOnMainPager) {
                            navController.safePopBackStack()
                        }
                        true
                    }

                    onDispose {
                        GamepadShortcuts.onPageTarget = null
                        GamepadShortcuts.onGlobalBack = null
                    }
                }

                val isNavBarVisible by remember(shouldShowNavBar, navBarRevealGateOpen) {
                    derivedStateOf {
                        (shouldShowNavBar && navBarRevealGateOpen) ||
                            navBarVisibilityProgressState.value > 0.001f
                    }
                }

                if (isNavBarVisible) {
                    if (isLandscape) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterEnd)
                                .fillMaxHeight()
                                // Offset in layout phase rather than graphicsLayer so Haze receives updated bounds each frame.
                                .layout { measurable, constraints ->
                                    val placeable = measurable.measure(constraints)
                                    layout(placeable.width, placeable.height) {
                                        val offsetX = (placeable.width * (1f - navBarVisibilityProgressState.value)).roundToInt()
                                        placeable.place(offsetX, 0)
                                    }
                                }
                        ) {
                            // Pages reserve their own end clearance for the dock; avoid adding extra inset here.
                            zr.darkniusx.ui.component.NavDock(
                                items = navItems,
                                selectedRoute = currentRoute,
                                // Landscape omits the top app bar, so the dock displays the current page title.
                                title = stringResource(
                                    navItems.firstOrNull { it.route == currentRoute }?.labelRes
                                        ?: R.string.app_name
                                ),
                                onItemSelected = onNavSelected,
                                blurring = isBlurEnabled,
                                accentPanel = currentPersonalization().vibrantNav && !isBlurEnabled,
                                scale = currentPersonalization().navScale,
                                spacing = currentPersonalization().navSpacing,
                                cornerFraction = currentPersonalization().navRadius,
                                labels = currentPersonalization().navLabels != NavLabelMode.Never,
                                hazeState = hazeState
                            )
                        }
                    } else {
                        Box(
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .fillMaxWidth()
                                // Place in the layout phase rather than graphicsLayer (see the dock above).
                                .layout { measurable, constraints ->
                                    val placeable = measurable.measure(constraints)
                                    layout(placeable.width, placeable.height) {
                                        val offsetY = (placeable.height * (1f - navBarVisibilityProgressState.value)).roundToInt()
                                        placeable.place(0, offsetY)
                                    }
                                }
                        ) {
                            BottomNavBar(
                                items = navItems,
                                selectedRoute = currentRoute,
                                pagerState = pagerState,
                                selectionRouteOverride = navSelectionPage?.let { pagerRoutes[it] },
                                isBlurEnabled = isBlurEnabled,
                                hazeState = hazeState,
                                navStyle = currentPersonalization().navStyle,
                                navShape = currentPersonalization().navRadius,
                                navLabels = currentPersonalization().navLabels,
                                // Blur overrides bar tint regardless of the saved preference.
                                vibrantNav = currentPersonalization().vibrantNav && !isBlurEnabled,
                                navScale = currentPersonalization().navScale,
                                navSpacing = currentPersonalization().navSpacing,
                                modifier = Modifier.align(Alignment.BottomCenter),
                                onItemSelected = onNavSelected
                            )
                        }
                    }
                }
                
                val navBarHeight = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                // Bottom scrim only applies in portrait where the bar sits over the navigation inset.
                if (!isLandscape && navBarHeight > 32.dp) {
                    val colorScheme = MaterialTheme.colorScheme
                    val bottomScrimGradient = remember(colorScheme) {
                        Brush.verticalGradient(
                            0.0f to Color.Transparent,
                            0.1f to colorScheme.surface.copy(alpha = 0.3f),
                            0.2f to colorScheme.surface.copy(alpha = 0.4f),
                            0.3f to colorScheme.surface.copy(alpha = 0.5f),
                            0.4f to colorScheme.surface.copy(alpha = 0.7f),
                            0.5f to colorScheme.surface.copy(alpha = 0.8f),
                            0.6f to colorScheme.surface.copy(alpha = 0.9f),
                            1.0f to colorScheme.surface
                        )
                    }

                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(navBarHeight + 12.dp)
                            .align(Alignment.BottomCenter)
                            .background(bottomScrimGradient)
                    )
                }

                AnimatedVisibility(
                    visible = rootStatus && moduleInstalled && pendingReboot && rawRoute in bottomBarRoutes && isFabVisible.value,
                    enter = scaleIn(animationSpec = tween(300, easing = FastOutSlowInEasing)) + fadeIn(),
                    exit = scaleOut(animationSpec = tween(200, easing = FastOutLinearInEasing)) + fadeOut(),
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(
                            end = 24.dp + (if (isLandscape) NAV_DOCK_CLEARANCE else 0.dp),
                            bottom = (if (isLandscape) 32.dp else 116.dp) +
                                WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                        )
                ) {
                    ExtendedFloatingActionButton(
                        onClick = {
                            rebootDialog.showConfirm(
                                title = context.getString(R.string.dialog_reboot_required_title),
                                content = context.getString(R.string.dialog_reboot_required_content),
                                confirm = context.getString(R.string.reboot),
                                dismiss = context.getString(R.string.dialog_update_available_dismiss)
                            )
                        },
                        icon = { Icon(Icons.Rounded.RestartAlt, contentDescription = stringResource(R.string.reboot)) },
                        text = { Text(stringResource(R.string.reboot), fontWeight = FontWeight.Bold) },
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                        contentColor = MaterialTheme.colorScheme.onErrorContainer,
                        elevation = FloatingActionButtonDefaults.elevation(defaultElevation = 6.dp)
                    )
                }
            }
            ConfirmDialogHost(handle = updateDialog)
            ConfirmDialogHost(handle = rebootDialog)
            InstallingDialogHost(handle = installingDialog)
            
            zr.darkniusx.ui.component.ExitPopup(
                visible = showExitConfirm,
                onDismiss = { showExitConfirm = false },
                onConfirm = { (context as? android.app.Activity)?.finishAffinity() }
            )
        }
    }
}

/** Shared tab list reused by both the main shell and the Personalization preview. */
val DARKNIUSX_NAV_ITEMS = listOf(
    NavItem("home", R.string.nav_home, Icons.Rounded.Home),
    NavItem("applist", R.string.nav_applist, Icons.Rounded.Widgets),
    NavItem("tools", R.string.nav_tools, Icons.Rounded.Build),
    NavItem("tweaks", R.string.nav_tweaks, Icons.Rounded.SettingsInputComponent),
    NavItem("settings", R.string.nav_settings, Icons.Rounded.Settings)
)

@Composable
fun BottomNavBar(
    items: List<NavItem>,
    selectedRoute: String,
    onItemSelected: (String) -> Unit,
    modifier: Modifier = Modifier,
    isBlurEnabled: Boolean = false,
    hazeState: HazeState? = null,
    pagerState: PagerState? = null,
    // Locks highlight to a tapped route during programmatic scrolls; null follows pager drag.
    selectionRouteOverride: String? = null,
    navStyle: NavStyle = NavStyle.Floating,
    vibrantNav: Boolean = false,
    navScale: Float = 1f,
    navSpacing: Float = 1f,
    navShape: Float = 0.5f,
    navLabels: NavLabelMode = NavLabelMode.SelectedOnly,
    // Disabled in the Personalization preview so taps bubble to the parent card.
    interactive: Boolean = true,
    // Disabled in the Personalization preview where the bar sits inside a card, not at the screen edge.
    applySystemNavInset: Boolean = true
) {
    // Use Animatable rather than rememberTransition; wildcard animation.core.* shadows Transition.animateFloat.
    val pinnedAnim = remember { Animatable(if (navStyle == NavStyle.Pinned) 1f else 0f) }
    LaunchedEffect(navStyle) {
        pinnedAnim.animateTo(
            targetValue = if (navStyle == NavStyle.Pinned) 1f else 0f,
            animationSpec = spring(
                dampingRatio = Spring.DampingRatioLowBouncy,
                stiffness = Spring.StiffnessMediumLow
            )
        )
    }
    // Clamp spring overshoot so derived paddings cannot go negative and throw.
    val pinnedProgress = pinnedAnim.value.coerceIn(0f, 1f)
    val pinned = navStyle == NavStyle.Pinned
    // Fixed at 0f because only floating style ships; keeps the pinned interpolation code intact.
    val pinnedProgressNow = 0f
    val floatingAmount = 1f - pinnedProgressNow
    // Only use a transparent surface when a haze source exists behind it.
    val blurring = isBlurEnabled && hazeState != null

    val screenWidth = LocalConfiguration.current.screenWidthDp.dp
    val floatingMaxWidth =
        (screenWidth - NAV_FLOATING_MIN_MARGIN * navScale * navSpacing * 2)

    val accentBar = vibrantNav

    // Pre-measure label widths once per composition so swipe interpolation avoids per-frame text layout.
    val labelMeasurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val labelStyle = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold)
    val labelWidths = items.map { item ->
        with(density) {
            labelMeasurer.measure(
                text = AnnotatedString(stringResource(item.labelRes)),
                style = labelStyle
            ).size.width.toDp()
        }
    }

    // Percent-based so 100% stays a true capsule regardless of bar height.
    val barRadius = RoundedCornerShape(percent = (navShape * 100).toInt())

    val navInset = if (applySystemNavInset) {
        WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    } else {
        0.dp
    }
    // Apply bottom inset manually rather than windowInsetsPadding to avoid double-insetting across styles.
    val insetPadding = Modifier.padding(bottom = navInset * floatingAmount)

    Box(
        modifier = modifier
            // Exclude the entire nav bar subtree from D-pad focus.
            .focusProperties { canFocus = false }
            .fillMaxWidth()
            .then(insetPadding)
            // Horizontal margin lives on the inner Row so the surface hugs its content evenly.
            .padding(vertical = NAV_FLOATING_OUTER_PAD * navScale * floatingAmount),
        contentAlignment = Alignment.Center
    ) {
        Surface(
            modifier = Modifier
                // Keep width boolean because fillMaxWidth(0f) collapses to zero instead of wrapping content.
                // widthIn caps floating width so long translations cannot overflow the viewport.
                .then(if (pinned) Modifier.fillMaxWidth() else Modifier.wrapContentWidth())
                .widthIn(max = if (pinned) Dp.Unspecified else floatingMaxWidth)
                .clip(barRadius)
                .then(if (blurring) Modifier.hazeBlur(
                                input = HazeInput.Sources(hazeState),
                                style = HazeBlurStyle.Material3(
                                    containerColor = if (accentBar) {
                                        MaterialTheme.colorScheme.primaryContainer
                                            .darken(NAV_BAR_DARKEN).copy(alpha = 0.4f)
                                    } else {
                                        MaterialTheme.colorScheme.surfaceContainer.copy(alpha = 0.4f)
                                    }
                                ) { blurRadius(24.dp) }
                            ) else Modifier),
            shape = barRadius,
            // Darken primaryContainer for vibrant bars so OEM neutral surfaceContainer values don't wash it out.
            color = when {
                blurring -> Color.Transparent
                accentBar -> MaterialTheme.colorScheme.primaryContainer.darken(NAV_BAR_DARKEN)
                pinned -> MaterialTheme.colorScheme.surfaceContainerHigh
                else -> MaterialTheme.colorScheme.surfaceContainer
            },
            shadowElevation = if (isBlurEnabled || pinned) 0.dp else 8.dp
        ) {
            val navItemsContent: @Composable (Modifier) -> Unit = { pillModifier ->
                items.forEachIndexed { index, item ->
                    // Isolate pager offset reads in derivedStateOf so drags only recompose the affected pills.
                    val progress by remember(index, selectionRouteOverride) {
                        pagerState?.let { state ->
                            derivedStateOf {
                                if (selectionRouteOverride != null) {
                                    if (selectionRouteOverride == item.route) 1f else 0f
                                } else {
                                    val distance = (state.currentPage - index) + state.currentPageOffsetFraction
                                    1f - kotlin.math.abs(distance).coerceIn(0f, 1f)
                                }
                            }
                        } ?: derivedStateOf { if (selectedRoute == item.route) 1f else 0f }
                    }
                    NavPill(
                        item = item,
                        selectionProgress = progress,
                        labelWidth = labelWidths[index] + 5.dp,
                        isBlurEnabled = isBlurEnabled,
                        labelMode = navLabels,
                        pinnedProgress = pinnedProgressNow,
                        accentBar = accentBar,
                        sizeScale = navScale,
                        interactive = interactive,
                        modifier = pillModifier,
                        // Snap during manual drags so per-frame target updates don't continuously restart the tween.
                        animationSpec = if (
                            selectionRouteOverride == null && pagerState?.isScrollInProgress == true
                        ) snap() else NAV_PILL_SPEC,
                        selectionProgressAnimationSpec = if (
                            selectionRouteOverride == null && pagerState?.isScrollInProgress == true
                        ) snap() else NAV_PILL_PROGRESS_SPEC,
                        onClick = { onItemSelected(item.route) }
                    )
                }
            }

            Row(
                    modifier = Modifier
                        .then(if (pinned) Modifier.fillMaxWidth() else Modifier.wrapContentWidth())
                        .padding(
                            horizontal = (if (navLabels == NavLabelMode.Always) NAV_FLOATING_ALWAYS_MIN_MARGIN else NAV_FLOATING_MIN_MARGIN) * navScale * navSpacing *
                                floatingAmount,
                            vertical = (if (navLabels == NavLabelMode.Always) NAV_BAR_ALWAYS_VERTICAL_PAD else NAV_BAR_VERTICAL_PAD) * navScale * floatingAmount
                        )
                        // Extend pinned row past the gesture inset so the background reaches the bottom edge.
                        .padding(bottom = navInset * pinnedProgress),
                    horizontalArrangement = Arrangement.spacedBy(
                        NAV_PILL_GAP * navScale * navSpacing * floatingAmount,
                        Alignment.CenterHorizontally
                    ),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    // Decorative L1/R1 controller hints; bar root is excluded from D-pad focus.
                    zr.darkniusx.ui.component.GamepadShoulderHint(left = true)
                    // Omit weight when floating (weight(0f) throws) so tabs size to their labels instead of dividing evenly.
                    navItemsContent(
                        if (pinnedProgress > 0.01f) Modifier.weight(pinnedProgress) else Modifier
                    )
                    zr.darkniusx.ui.component.GamepadShoulderHint(left = false)
            }
        }
    }
}

@Composable
private fun NavPill(
    item: NavItem,
    selectionProgress: Float,
    labelWidth: Dp,
    isBlurEnabled: Boolean = false,
    labelMode: NavLabelMode = NavLabelMode.SelectedOnly,
    pinnedProgress: Float = 0f,
    accentBar: Boolean = false,
    sizeScale: Float = 1f,
    interactive: Boolean = true,
    animationSpec: FiniteAnimationSpec<Color> = NAV_PILL_SPEC,
    selectionProgressAnimationSpec: FiniteAnimationSpec<Float> = NAV_PILL_PROGRESS_SPEC,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val interactionSource = remember { MutableInteractionSource() }
    val isPressed by interactionSource.collectIsPressedAsState()
    val progress by animateFloatAsState(
        targetValue = selectionProgress.coerceIn(0f, 1f),
        animationSpec = selectionProgressAnimationSpec,
        label = "selectionProgress"
    )
    val isPinned = pinnedProgress > 0.5f
    // Boolean only for color targets; pill width interpolates continuously via progress.
    val isSelected = progress > 0.5f

    val scale by animateFloatAsState(
        targetValue = if (isPressed) 0.95f else 1f,
        animationSpec = androidx.compose.animation.core.spring(
            dampingRatio = androidx.compose.animation.core.Spring.DampingRatioMediumBouncy,
            stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow
        ),
        label = "scale"
    )

    val stackedAmount = if (labelMode == NavLabelMode.Always) 1f else pinnedProgress.coerceIn(0f, 1f)
    val stacked = stackedAmount > 0.5f
    val primary = MaterialTheme.colorScheme.primary
    val onPrimary = MaterialTheme.colorScheme.onPrimary
    val onTile = if (accentBar) MaterialTheme.colorScheme.onPrimaryContainer
        else MaterialTheme.colorScheme.onSurfaceVariant
    // Keep primaryContainer undarkened so unselected tiles separate from the darkened bar surface.
    val unselectedBg = if (accentBar) MaterialTheme.colorScheme.primaryContainer
        else MaterialTheme.colorScheme.surfaceColorAtElevation(1.dp)

    // Separate spring from press scale so selection bounce and press feedback don't fight.
    val selectionScale by androidx.compose.animation.core.animateFloatAsState(
        targetValue = if (isPinned) 1f else 1f + 0.10f * progress,
        animationSpec = androidx.compose.animation.core.spring(
            dampingRatio = androidx.compose.animation.core.Spring.DampingRatioMediumBouncy,
            stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow
        ),
        label = "selectionScale"
    )

    val bgColor by animateColorAsState(
        targetValue = when {
            // Stacked mode highlights the icon disc instead; pinned relies on icon tint alone.
            isPinned || stacked -> Color.Transparent
            // Translucent fill under blur so tiles blend with the 40% opaque bar surface.
            isBlurEnabled -> if (isSelected) primary.copy(alpha = 0.25f) else unselectedBg.copy(alpha = 0.55f)
            else -> if (isSelected) primary else unselectedBg
        },
        animationSpec = animationSpec,
        label = "bgColor"
    )

    val contentColor by animateColorAsState(
        targetValue = when {
            isPinned && isSelected -> primary
            isPinned -> onTile
            isSelected -> if (isBlurEnabled) primary else onPrimary
            else -> onTile
        },
        animationSpec = animationSpec,
        label = "contentColor"
    )

    // Stacked labels sit outside the icon disc, so selected labels use primary instead of onPrimary.
    val labelColor by animateColorAsState(
        targetValue = if (isSelected) primary else onTile,
        animationSpec = animationSpec,
        label = "labelColor"
    )

    // The stacked mode's only highlight: a disc behind the selected icon.
    val stackedIconBg by animateColorAsState(
        targetValue = when {
            isPinned -> Color.Transparent
            isSelected -> if (isBlurEnabled) primary.copy(alpha = 0.25f) else primary
            else -> Color.Transparent
        },
        animationSpec = animationSpec,
        label = "stackedIconBg"
    )

    val shape = RoundedCornerShape(24.dp)

    val labelFraction = when (labelMode) {
        NavLabelMode.Always -> 1f
        NavLabelMode.SelectedOnly -> progress
        NavLabelMode.Never -> 0f
    }

    val icon: @Composable () -> Unit = {
        Icon(
            imageVector = item.icon,
            contentDescription = null,
            tint = contentColor,
            modifier = Modifier.size((if (stacked) 22.dp else 24.dp) * sizeScale)
        )
    }

    if (stacked) {
        Column(
            modifier = modifier
                .scale(scale * selectionScale)
                .height((56.dp + 8.dp * stackedAmount) * sizeScale)
                .defaultMinSize(minWidth = 48.dp * sizeScale)
                .clip(shape)
                .background(bgColor)
                .focusProperties { canFocus = false }
                .then(
                    if (interactive) Modifier.clickable(
                        interactionSource = interactionSource,
                        indication = null,
                        onClick = onClick
                    ) else Modifier
                )
                .padding(horizontal = NAV_PILL_PAD_X * sizeScale),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(stackedIconBg)
                    .padding(horizontal = 10.dp, vertical = 3.dp)
            ) { icon() }
            Text(
                text = stringResource(item.labelRes),
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Medium,
                color = labelColor,
                maxLines = 1,
                softWrap = false,
                textAlign = TextAlign.Center,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    // Avoid fillMaxWidth here; inside a wrap-content Row it collapses or misaligns the label.
                    .wrapContentWidth()
                    .padding(top = 3.dp)
                    .alpha(labelFraction * stackedAmount)
            )
        }
    } else {
        Row(
            modifier = modifier
                .scale(scale * selectionScale)
                .height((if (isPinned) 56.dp else 48.dp) * sizeScale)
                .defaultMinSize(minWidth = 48.dp * sizeScale)
                .clip(shape)
                .background(bgColor)
                .focusProperties { canFocus = false }
                .then(
                    if (interactive) Modifier.clickable(
                        interactionSource = interactionSource,
                        indication = null,
                        onClick = onClick
                    ) else Modifier
                )
                .padding(horizontal = NAV_PILL_PAD_INLINE_X * sizeScale),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center
        ) {
            icon()
            Box(
                modifier = Modifier
                    .width(labelWidth * labelFraction)
                    .clipToBounds()
            ) {
                Text(
                    text = stringResource(item.labelRes),
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                    color = contentColor,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .padding(start = 5.dp)
                        .alpha(labelFraction)
                )
            }
        }
    }
}

/** Maximum width for a stacked tab label so long translations don't crowd neighbors. */
private val NAV_STACKED_MAX_LABEL = 96.dp

/** Darkens [amount] toward black in approximate linear light to avoid muddy sRGB desaturation. */
private fun Color.darken(amount: Float): Color {
    fun channel(c: Float): Float =
        (1f - amount) * c + amount * (c * c * (c * 0.3053f + 0.6822f) + c * 0.0123f)
    return Color(
        red = channel(red),
        green = channel(green),
        blue = channel(blue),
        alpha = alpha
    )
}

/** Darkening factor for vibrant bar surfaces so tiles stay distinct from the bar. */
private const val NAV_BAR_DARKEN = 0.72f

private val NAV_FLOATING_MIN_MARGIN = 8.dp
private val NAV_FLOATING_ALWAYS_MIN_MARGIN = 10.dp
private val NAV_PILL_GAP = 4.dp

private val NAV_BAR_VERTICAL_PAD = 10.dp
private val NAV_BAR_ALWAYS_VERTICAL_PAD = 5.dp

private val NAV_FLOATING_OUTER_PAD = 20.dp

private val NAV_PILL_PAD_X = 4.dp

private val NAV_PILL_PAD_INLINE_X = 8.dp
