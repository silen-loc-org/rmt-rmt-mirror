// A `Long` operator over a value of a type parameter (`Stat<Long>.value`, erased to `Object`): cast to `Number` and read
// with `longValue`, on either side. A bounded type parameter's member call (`value.toDouble()` of `T : Number`) casts
// the property to its bound first.
data class Stat<T>(val label: String, val value: T)

class Box<T>(val value: T)

fun <T : Number> Stat<T>.scaled(k: Int): Double = value.toDouble() * k

fun main() {
    val s1 = Stat("int", 5)
    val s2 = Stat("long", 6_000_000_000L)
    println(s2.value + s1.value)
    println(s1.scaled(3))
    val a = Box(5L)
    println(a.value + 1L)
    println(a.value * 2)
}
