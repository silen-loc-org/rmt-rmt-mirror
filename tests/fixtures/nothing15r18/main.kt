fun fail(message: String): Nothing {
    throw IllegalStateException(message)
}

fun check(n: Int): Int {
    if (n > 3) fail("too big")
    return n
}

fun main() {
    println(check(2))
}
