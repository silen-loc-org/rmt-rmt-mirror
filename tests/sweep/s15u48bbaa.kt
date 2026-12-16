// Discarded user inline calls whose receiver is a wide (`Long`/`Double`) value: the expansion ends in a wide load.
inline fun Long.tapL(block: (Long) -> Unit): Long {
    block(this)
    return this
}

inline fun Double.tapD(block: (Double) -> Unit): Double {
    block(this)
    return this
}

fun runL(x: Long) {
    x.tapL { println(it) }
}

fun runD(x: Double) {
    x.tapD { println(it) }
}

fun constL() {
    5L.tapL { println(it + 1) }
}

fun emptyD(x: Double) {
    x.tapD { }
}

fun constD() {
    2.5.tapD { println(it * 2.0) }
}

fun main() {
    runL(5L)
    runD(2.5)
    constL()
    emptyD(1.5)
    constD()
    println("done")
}
