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

fun main() {
    runL(5L)
    runD(2.5)
}
