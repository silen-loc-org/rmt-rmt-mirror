inline fun loopy(): Int {
    while (true) {
        return 1
    }
}

inline fun <T> retry(times: Int, block: () -> T): T {
    var attempt = 0
    while (true) {
        attempt++
        try {
            return block()
        } catch (e: IllegalStateException) {
            if (attempt >= times) throw e
        }
    }
}

inline fun countUp(limit: Int): Int {
    var i = 0
    while (true) {
        i++
        if (i > limit) return i
    }
}

inline fun pickOr(c: Boolean, a: Int): Int {
    if (c) return a
    throw IllegalStateException("no value")
}

fun useLoopy(): Int {
    return loopy()
}

fun useRetry(): String {
    return retry(3) { "ok" }
}

fun useCount(): Int {
    return countUp(4) * 2
}

fun usePick(c: Boolean): Int {
    return pickOr(c, 7)
}

fun main() {
    println(loopy())
    println(useLoopy())
    println(useRetry())
    println(useCount())
    println(usePick(true))
    println(countUp(2))
    println(loopy())
}
