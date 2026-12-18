package zr.darkniusx.ui.navigation

/** Pure ViewModel-store route selector, kept separate from Compose for JVM unit tests without a NavController. */
internal object ScopedStore {

    /** Sentinel meaning "use the composition's own owner". */
    const val AMBIENT = "<ambient>"

    fun resolve(
        requestedRoute: String,
        currentRoute: String?,
        isOnStack: (String) -> Boolean
    ): String = when {
        isOnStack(requestedRoute) -> requestedRoute

        // Direct entry (e.g. Quick Profile tile) has no parent on stack; fall back to this screen's entry.
        // Guard against blank routes, which NavBackStackEntry can report when no stack exists.
        currentRoute != null && currentRoute.isNotBlank() -> currentRoute

        // Deep link with no stack at all: nothing to share with.
        else -> AMBIENT
    }
}
