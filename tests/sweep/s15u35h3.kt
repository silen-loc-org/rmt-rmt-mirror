// `return@label` of an inlined lambda of a user inline function leaves the lambda with its value (row 15u35h3).
inline fun repeatUntil(limit: Int, body: (Int) -> Boolean): Int {
    var i = 0
    while (i < limit) {
        if (body(i)) return i
        i++
    }
    return -1
}

fun main() {
    val lambdaResult = repeatUntil(100) { i ->
        if (i == 5) return@repeatUntil 99 == 99
        false
    }
    println(lambdaResult)
}
