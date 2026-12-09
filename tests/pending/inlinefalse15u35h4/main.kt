// A constant `false` lambda in `if (body(i)) return i`: kotlinc keeps the test (`iconst_0; ifeq`), rmt drops it.
inline fun repeatUntil(limit: Int, body: (Int) -> Boolean): Int {
    var i = 0
    while (i < limit) {
        if (body(i)) return i
        i++
    }
    return -1
}

fun main() {
    println(repeatUntil(3) { false })
}
