// Callable references to functions with a value class of a primitive among their parameters: a top-level function, a
// member (bound and unbound) and a constructor, stored in a local, passed to a generic function and to a non-generic one.
@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Id(val v: Long)

fun szQ(k: Qty): Int = k.units * 2

fun szI(k: Id): Long = k.v + 1

class Box(val base: Int) {
    fun sz(k: Qty): Int = k.units + base
    fun szId(k: Id): Long = k.v * base
}

fun <X> app(f: (Qty) -> X, t: Qty): X = f(t)

fun appI(f: (Qty) -> Int, t: Qty): Int = f(t) + 1

fun <X> appId(f: (Id) -> X, t: Id): X = f(t)

fun main() {
    val g: (Qty) -> Int = ::szQ
    println(g(Qty(2)))
    println(app(::szQ, Qty(3)))
    println(appI(::szQ, Qty(4)))
    println(appId(::szI, Id(5)))
    val b = Box(10)
    val bound: (Qty) -> Int = b::sz
    println(bound(Qty(2)))
    val unbound: (Box, Qty) -> Int = Box::sz
    println(unbound(b, Qty(5)))
    println(app(b::sz, Qty(6)))
    val ub: (Box, Id) -> Long = Box::szId
    println(ub(b, Id(7)))
    println(appId(b::szId, Id(8)))
    val make: (Int) -> Qty = ::Qty
    println(app({ q: Qty -> q.units }, make(9)))
    val mkId: (Long) -> Id = ::Id
    println(appId(::szI, mkId(10L)))
}
