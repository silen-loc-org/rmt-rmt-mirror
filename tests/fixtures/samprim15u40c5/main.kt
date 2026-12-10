// A SAM conversion of a generic `fun interface` whose result is a value class over a primitive (`Qty`, `Id`): the
// lambda's method returns the box, which the call site unboxes.
fun interface Maker<T> {
    fun make(seed: Int): T
}

@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Id(val v: Long)

fun <X> useMaker(m: Maker<X>, s: Int): X = m.make(s)

fun main() {
    val m = Maker<Qty> { seed -> Qty(seed * 2) }
    println(m.make(5).units)
    println(useMaker(Maker<Qty> { Qty(it * 3) }, 2).units)
    val mi = Maker<Id> { seed -> Id(seed.toLong() + 100L) }
    println(mi.make(7).v)
    println(useMaker(Maker<Id> { Id(it.toLong() * 4L) }, 3).v)
}
