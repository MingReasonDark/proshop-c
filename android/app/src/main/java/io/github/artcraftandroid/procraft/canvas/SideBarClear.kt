package io.github.artcraftandroid.procraft.canvas

/** A rectangle in window pixels: the side bar's, as it shows. */
internal data class BarRect(val left: Float, val top: Float, val right: Float, val bottom: Float)

/**
 * Where a window [width] by [height] at ([x], [y]) goes to keep clear of the side bar [bar]
 * (the gap beside it already in [bar]): only where the two overlap up and down, and then to
 * the nearer side of the bar that stays on the screen [screenWidth] wide. Above or below the
 * bar the window reaches the screen's edge, as it should: the bar takes the middle of its
 * side, not the whole of it.
 */
internal fun clearOfSideBar(
    x: Float,
    y: Float,
    width: Float,
    height: Float,
    bar: BarRect?,
    screenWidth: Float,
): Float {
    bar ?: return x
    if (!(x < bar.right && bar.left < x + width && y < bar.bottom && bar.top < y + height)) return x
    val left = bar.left - width
    val right = bar.right
    val fits = { to: Float -> to >= 0f && to + width <= screenWidth }
    return when {
        fits(left) && fits(right) -> if (kotlin.math.abs(x - left) <= kotlin.math.abs(x - right)) left else right
        fits(left) -> left
        fits(right) -> right
        else -> x
    }
}
