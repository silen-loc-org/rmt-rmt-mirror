// Boxed initializers of reference-typed properties: top level, class, companion and object.
val plain: Any? = 5
val num: Number = 5
val cmp: Comparable<Int> = 5
val ch: Any? = 'c'
val flag: Any = true
val big: Any = 2.5
val nullableInt: Int? = 7

class Holder {
    val a: Any? = 5
    val n: Number = 7L
    companion object {
        val k: Any = 3
        val kn: Number = 2.5f
    }
}

object Settings {
    val enabled: Any = false
    var last: Any? = 'x'
}

fun main() {
    println(plain)
    println(num.toDouble() + 1.0)
    println(cmp.compareTo(3))
    println(ch)
    println(flag)
    println(big)
    println(nullableInt)
    println(Holder().a)
    println(Holder().n.toInt() * 2)
    println(Holder.k)
    println(Holder.kn)
    println(Settings.enabled)
    println(Settings.last)
}
