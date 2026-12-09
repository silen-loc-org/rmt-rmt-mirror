// reified type parameters: `x is T`, `T::class` in when, `firstOfType<T>`, enumValues<E>() over Enum<E>.
inline fun <reified T> isOf(x: Any?): Boolean = x is T

inline fun <reified T : Number> sumAs(xs: List<Any>): T {
    var total = 0.0
    for (x in xs) if (x is Number) total += x.toDouble()
    return when (T::class) {
        Int::class -> total.toInt() as T
        Long::class -> total.toLong() as T
        else -> total as T
    }
}

inline fun <reified T> firstOfType(xs: List<Any>): T? {
    for (x in xs) if (x is T) return x
    return null
}

inline fun <reified E : Enum<E>> names(): List<String> = enumValues<E>().map { it.name }

enum class Color { RED, GREEN }

fun main() {
    println(isOf<Int>(3))
    println(isOf<Long>(3))
    println(isOf<String>("s"))
    println(isOf<Char>('c'))
    val si: Int = sumAs(listOf(1, 2.9, 3L))
    println(si)
    val sl: Long = sumAs(listOf(10, 20))
    println(sl * 3)
    val sd = sumAs<Double>(listOf(0.5, 0.25))
    println(sd)
    println(firstOfType<Int>(listOf("a", 4, 5)))
    println(firstOfType<String>(listOf(1, "z")))
    println(firstOfType<Long>(listOf(1, 2)) ?: -1L)
    println(names<Color>())
    println(isOf<Int?>(null))
}
