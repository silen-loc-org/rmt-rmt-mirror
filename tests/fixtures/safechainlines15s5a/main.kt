fun h(n: String): String? = if (n.isEmpty()) null else n

fun String.lo(): String = this + "a"

fun String.up(): String = this + "b"

fun bearer(n: String) = h(n)
    ?.trim()
    ?.takeIf { it.startsWith("B", true) }
    ?.substringAfter(' ')

fun trimmed(n: String) = h(n)
    ?.trim()
    ?.substringAfter(' ')

fun lowered(n: String) = h(n)
    ?.lowercase()
    ?.uppercase()
    ?.substringAfter(' ')

fun one(n: String) = h(n)
    ?.lowercase()

fun plain(n: String) = h(n)
    ?.lo()
    ?.up()
    ?.substringAfter(' ')

fun both(a: List<Int>, b: List<Int>) = a.isEmpty() &&
    b.all { it > 0 }

fun main() {
    println(bearer("Bearer x"))
    println(trimmed(" a b "))
    println(lowered("A B"))
    println(one("X"))
    println(plain("a b"))
    println(both(listOf(), listOf(1)))
}
