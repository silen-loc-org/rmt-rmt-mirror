// Any? and Nothing? mixes: nullable results of generic functions, elvis chains, and failing calls.
fun fail(msg: String): Nothing = throw IllegalStateException(msg)

fun <T> orFail(x: T?, msg: String): T = x ?: fail(msg)

@Suppress("UNCHECKED_CAST")
fun <T> unwrapOr(x: Any?, default: T): T {
    return if (x == null) default else x as T
}

fun pickAny(flag: Int): Any? = when (flag) {
    0 -> null
    1 -> "one"
    2 -> 2L
    3 -> listOf<Any?>(null)
    else -> Unit
}

fun nothingOrNull(flag: Boolean): Nothing? = if (flag) null else null

fun <T> chain(vararg xs: T?): List<T> {
    val out = ArrayList<T>()
    for (x in xs) out.add(x ?: continue)
    return out
}

class Slot(val label: String, var content: Any? = null)

fun main() {
    println(pickAny(0))
    println(pickAny(1))
    println(pickAny(2))
    println(pickAny(3))
    println(pickAny(9))
    println(listOf(pickAny(0), pickAny(2), pickAny(4)))
    println(unwrapOr(null, 5))
    println(unwrapOr("text", 5))
    println(unwrapOr(pickAny(1), "dflt"))
    println(unwrapOr<Long>(7L, 0L))
    println(orFail(pickAny(1), "no value"))
    println(orFail(3, "unused"))
    println(chain(1, null, 3))
    println(chain<String>(null, null))
    println(chain("a", null, "b"))
    println(nothingOrNull(true))
    val maybeNothing: Nothing? = nothingOrNull(false)
    println(maybeNothing)
    println(maybeNothing ?: "replaced")

    val slots = listOf(Slot("a", 1), Slot("b"), Slot("c", "three"), Slot("d", null))
    println(slots.map { it.content })
    println(slots.map { it.content ?: "empty" })
    println(slots.mapNotNull { it.content })
    println(slots.filter { it.content == null }.map { it.label })
    slots[1].content = listOf(2.0)
    println(slots[1].content)
    println(slots.count { it.content is String })

    val r1 = runCatching { orFail<String>(null, "missing a") }
    println(r1.exceptionOrNull()?.message)
    val r2 = runCatching { orFail(pickAny(2), "missing b") }
    println(r2)
    val r3 = runCatching<Nothing> { fail("always") }
    println(r3.isFailure)
    println(r3.exceptionOrNull()?.message)

    val values: List<Any?> = listOf(null, 1, "x", null, 'c')
    println(values.indexOf(null))
    println(values.lastIndexOf(null))
    println(values.filterNotNull().map { it.toString() })
    println(values.joinToString("|") { it?.toString() ?: "_" })
    val first: Any = values.firstOrNull { it is Char } ?: fail("no char")
    println(first)
    println(first == 'c')
    val tripled: Int? = (values[1] as? Int)?.let { it * 3 }
    println(tripled)
    println(values.getOrNull(10) ?: "out of range")
}
