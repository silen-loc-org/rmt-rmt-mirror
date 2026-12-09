// `total.toInt() as T` and `total.toLong() as T` in reified inline functions: a primitive value cast to `T`, and
// the marker of a reified `T : Number`, returned and used in a `when` over `T::class`.
inline fun <reified T : Number> conv(total: Double): T = total.toInt() as T

inline fun <reified T : Number> sumAs(total: Double): T {
    return when (T::class) {
        Int::class -> total.toInt() as T
        Long::class -> total.toLong() as T
        else -> total as T
    }
}

fun main() {
    val i: Int = conv(3.7)
    println(i)
    println(conv<Int>(9.5) + 1)
    val si: Int = sumAs(2.5)
    println(si)
    val sl: Long = sumAs(4.5)
    println(sl * 3)
}
