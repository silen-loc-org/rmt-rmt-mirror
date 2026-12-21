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
    println(mapTwice(2.5, { it.toInt() }, { it * it }))
}
