// Reified helpers: type filters, `is T` checks, `T::class.simpleName` and typed parsing.
inline fun <reified T> filterType(items: List<Any?>): List<T> {
    val out = ArrayList<T>()
    for (x in items) if (x is T) out.add(x)
    return out
}

inline fun <reified T> countType(items: List<Any?>): Int = items.count { it is T }

inline fun <reified T : Any> nameOf(): String = T::class.simpleName ?: "?"

inline fun <reified T> castOr(x: Any?, fallback: T): T = if (x is T) x else fallback

inline fun <reified T> classify(x: Any?): String = when (x) {
    is T -> "match:${x}"
    null -> "null"
    else -> "other"
}

@JvmInline
value class Meters(val v: Double)

class Point(val x: Int, val y: Int) {
    override fun toString(): String = "Point($x,$y)"
}

inline fun <reified T> parseAll(texts: List<String>, parse: (String) -> T?): List<T> =
    texts.mapNotNull(parse)

fun main() {
    val mixed: List<Any?> = listOf(1, "two", 3.0, null, 'c', 5, Meters(2.5), Point(1, 2), "six", true)
    println(filterType<Int>(mixed))
    println(filterType<String>(mixed))
    println(filterType<Double>(mixed))
    println(filterType<Char>(mixed))
    println(filterType<Boolean>(mixed))
    println(filterType<Meters>(mixed))
    println(filterType<Point>(mixed))
    println(filterType<Any>(mixed).size)
    println(filterType<Number>(mixed))
    println(countType<String>(mixed))
    println(countType<Int?>(mixed))
    println(nameOf<Point>())
    println(nameOf<String>())
    println(nameOf<Meters>())
    println(nameOf<List<Int>>())
    println(castOr<Int>(7, -1))
    println(castOr<Int>("7", -1))
    println(castOr<String?>(null, "dflt"))
    println(castOr(Meters(1.0), Meters(0.0)))
    println(classify<Int>(4))
    println(classify<Int>("4"))
    println(classify<Point>(null))
    println(classify<Meters>(Meters(3.0)))
    println(classify<CharSequence>("abc"))
    val nums = parseAll(listOf("1", "x", "3")) { it.toIntOrNull() }
    println(nums)
    val lens = parseAll(listOf("ab", "", "xyz")) { s -> s.length.takeIf { it > 0 } }
    println(lens)
    val metres = parseAll(listOf("2.5", "nope")) { s -> s.toDoubleOrNull()?.let { Meters(it) } }
    println(metres)
    println(metres.map { it.v * 2 })
    val pts = parseAll(listOf("1,2", "bad", "3,4")) { s ->
        val p = s.split(',')
        if (p.size == 2) Point(p[0].toInt(), p[1].toInt()) else null
    }
    println(pts)
    println(pts.sumOf { it.x + it.y })
    println(filterType<Point>(listOf(pts[0], "x", pts[1])).map { it.y })
    val anyList: List<Any> = listOf(Meters(0.5), 0.5)
    println(anyList)
    println(anyList.filterIsInstance<Meters>().single().v)
}
