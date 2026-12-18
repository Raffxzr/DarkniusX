package zr.darkniusx.ui.navigation

import androidx.compose.runtime.Composable
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.NavController

/**
 * Resolves a sub-screen's ViewModelStoreOwner to [route] when on the back stack so parent and child share state.
 * Falls back to the current entry or ambient owner on direct entry (e.g. Quick Profiles) to avoid missing-route crashes.
 */
@Composable
fun rememberScopedStoreOwner(
    navController: NavController,
    route: String
): ViewModelStoreOwner {
    // Fail fast if called outside a hosted NavHost instead of crashing later in viewModel().
    val ambient = checkNotNull(LocalViewModelStoreOwner.current) {
        "no ViewModelStoreOwner in the composition"
    }
    val currentEntry = navController.currentBackStackEntry
    val currentRoute = currentEntry?.destination?.route

    val resolved = ScopedStore.resolve(route, currentRoute) { candidate ->
        navController.findBackStackEntryOrNull(candidate) != null
    }

    return when (resolved) {
        ScopedStore.AMBIENT -> ambient
        else -> navController.findBackStackEntryOrNull(resolved) ?: ambient
    }
}

/** Returns the back-stack entry for [route], or null instead of throwing when absent. */
fun NavController.findBackStackEntryOrNull(route: String) =
    try {
        getBackStackEntry(route)
    } catch (_: IllegalArgumentException) {
        null
    }
