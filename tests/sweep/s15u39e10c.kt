@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Cents(val raw: Long)

@JvmInline
value class Meters(val v: Double)

inline fun <T> twice(t: T, f: (T) -> T): T = f(f(t))

inline fun <reified T> filterType(items: List<Any?>): List<T> {
    val out = ArrayList<T>()
    for (x in items) if (x is T) out.add(x)
    return out
}

inline fun <reified T> countType(items: List<Any?>): Int = items.count { it is T }

inline fun <reified T> kindOf(x: Any?): String = when (x) {
    is T -> "yes"
    is Qty -> "q"
    is Int -> "int"
    else -> "none"
}

fun qtyTwice() {
    val q = Qty(3)
    println(twice(q) { Qty(it.units + 1) }.units)
}

fun centsTwice() {
    val c = Cents(5L)
    println(twice(c) { Cents(it.raw * 2) }.raw)
}

fun metersTwice() {
    val m = Meters(1.5)
    println(twice(m) { Meters(it.v * 2) }.v)
}

fun reifiedTypes() {
    val mixed: List<Any?> = listOf(1, Qty(2), "s", Meters(3.0), Cents(4L))
    println(filterType<Qty>(mixed).size)
    println(filterType<Meters>(mixed).size)
    println(countType<Cents>(mixed))
    println(kindOf<Qty>(Qty(4)))
    println(kindOf<Int>(Qty(1)))
    println(kindOf<Meters>(Meters(2.0)))
    println(twice(Qty(2)) { Qty(it.units * 3) })
    val seven: Any? = mixed[0]
    println(kindOf<Qty>(seven))
}

fun main() {
    qtyTwice()
    centsTwice()
    metersTwice()
    reifiedTypes()
}
