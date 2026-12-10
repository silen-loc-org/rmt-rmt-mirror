// Extensions on nullable and generic receivers, extension properties, and member-versus-extension resolution.
fun String?.orDash(): String = if (this.isNullOrBlank()) "-" else this

fun <T> List<T>.secondOrNull(): T? = if (size >= 2) this[1] else null

fun <T : Comparable<T>> List<T>.isSortedAsc(): Boolean = zipWithNext().all { (a, b) -> a <= b }

val <T> List<T>.middle: T? get() = if (isEmpty()) null else this[size / 2]

val Int.isEven: Boolean get() = this % 2 == 0

fun Int.digits(): List<Int> = toString().map { it - '0' }

fun Map<String, Int>.total(): Int = values.sum()

fun <K, V> Map<K, V>.keysWhere(pred: (V) -> Boolean): List<K> = filter { pred(it.value) }.keys.toList()

open class Greeter {
    open fun hi(): String = "greeter"
}

class Loud : Greeter() {
    override fun hi(): String = "LOUD"
}

fun Greeter.hi(): String = "ext-greeter"

fun Greeter.shout(): String = hi().uppercase()

class Session(var user: String?) {
    fun who(): String = user.orDash()
}

fun main() {
    val names: List<String?> = listOf("ann", null, "  ", "bo")
    println(names.map { it.orDash() })
    println(listOf(1, 2, 3).secondOrNull())
    println(emptyList<Int>().secondOrNull())
    println(listOf(1, 3, 3, 9).isSortedAsc())
    println(listOf("b", "a").isSortedAsc())
    println(listOf(5, 6, 7, 8).middle)
    println(emptyList<String>().middle)
    println(7.isEven)
    println(4096.digits().sum())
    println(mapOf("a" to 3, "b" to 4).total())
    println(mapOf("x" to 1, "y" to 10, "z" to 20).keysWhere { it > 5 })
    val g: Greeter = Loud()
    println(g.hi())
    println(Loud().hi())
    println(g.shout())
    println(Session(null).who())
    val s = Session("zed")
    println(s.who())
    s.user = ""
    println(s.who())
}
