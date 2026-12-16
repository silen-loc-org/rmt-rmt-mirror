inline fun repeatUntil(limit: Int, crossinline body: (Int) -> Boolean): Int {
    var i = 0
    while (i < limit) {
        val go = body(i)
        if (!go) break
        i++
    }
    return i
}

inline fun <T, R> mapTwice(x: T, crossinline f: (T) -> R, g: (R) -> R): R = g(f(x))

class Counter {
    var hits = 0
    fun bump(): Int {
        hits++
        return hits
    }
}

fun main() {
    val counter = Counter()
    val c2 = repeatUntil(3) { counter.bump() > 0 }
    println("$c2 ${counter.hits}")
    val y = mapTwice(2L, { it.toInt() }, { it * it })
    println(y)
    val z = repeatUntil(2) { counter.bump() > 1 }
    println("$z ${counter.hits}")
}
