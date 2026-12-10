// Row 15u38u5f: a member read of a generic constructor call returned for a primitive result, as an expression body and as a return.
class W<V>(val v: V)

class Wrap<V>(val v: V, val n: Int)

fun wrapped(): Int = W<Int>(3).v

fun viaLocal(): Int {
    val w = W<Int>(4)
    return w.v
}

fun longs(): Long = W(5L).v

fun doubles(): Double {
    val d = W(2.5)
    return d.v
}

fun main() {
    println(wrapped())
    println(viaLocal())
    println(longs())
    println(doubles())
    println(Wrap(6, 1).v + 1)
}
