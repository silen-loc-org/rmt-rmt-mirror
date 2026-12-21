inline fun loopy(): Int {
    while (true) {
        return 1
    }
}

inline fun countUp(limit: Int): Int {
    var i = 0
    while (true) {
        i++
        if (i > limit) return i
    }
}

inline fun firstEven(start: Int): Int {
    var n = start
    while (true) {
        if (n % 2 == 0) return n
        n++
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
            println("retry $attempt after ${e.message}")
        }
    }
}

inline fun must(ok: Boolean, value: String): String {
    if (ok) return value
    throw IllegalStateException("not ok: $value")
}

var calls = 0

fun flaky(): String {
    calls++
    if (calls < 3) throw IllegalStateException("call $calls")
    return "done after $calls"
}

fun viaLoopy(): Int = loopy()

fun viaCount(): Int {
    return countUp(4) * 2
}

fun main() {
    println(loopy())
    println(viaLoopy())
    println(viaCount())
    println(firstEven(5))
    println(retry(5) { flaky() })
    println(must(true, "yes"))
    val size = countUp(3)
    println("size=$size")
    println(must(size > 0, "positive"))
}
