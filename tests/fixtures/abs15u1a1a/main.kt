// `Array(n, ::f)` with a library function of one `Int` (`kotlin.math.abs`, `@InlineOnly`): kotlinc inlines the
// function's `Math.abs` call with no line entries of its own, so the loop's increment keeps its own line and no call
// line restore follows the call.
import kotlin.math.abs

fun absInit(): Int {
    val a = Array(3, ::abs)
    return a[2]
}

fun main() {
    println(absInit())
}
