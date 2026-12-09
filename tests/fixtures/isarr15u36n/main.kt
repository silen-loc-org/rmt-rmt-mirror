fun describe(x: Any): String = when (x) {
    is IntArray -> "ints ${x.size}"
    is Array<*> -> "any array ${x.size}"
    else -> "other"
}

fun check(x: Any): Boolean = x is LongArray

fun main() {
    println(describe(intArrayOf(1, 2)))
    println(describe(arrayOf("a")))
    println(describe(3))
    println(check(longArrayOf(1L)))
}
