// A user inline function whose body is `return when (T::class) {..}`, called with `val` and as an argument:
// the `return`'s `nop` stays on the join before the `intValue` (row 15u41k1bb).
inline fun <reified T : Number> f(x: Number): T {
    return when (T::class) {
        Int::class -> x.toInt() as T
        Long::class -> x.toLong() as T
        else -> x as T
    }
}

inline fun <reified T : Number> sumAs(xs: List<Any>): T {
    var total = 0.0
    for (x in xs) if (x is Number) total += x.toDouble()
    return when (T::class) {
        Int::class -> total.toInt() as T
        Long::class -> total.toLong() as T
        else -> total as T
    }
}

fun main() {
    val i: Int = f(2.5)
    println(i)
    println(f<Int>(2.5))
    println(f<Long>(7.9))
    val si: Int = sumAs(listOf(1, 2.9, 3L))
    println(si)
    val sl: Long = sumAs(listOf(10, 20))
    println(sl * 3)
    val sd = sumAs<Double>(listOf(0.5, 0.25))
    println(sd)
}
