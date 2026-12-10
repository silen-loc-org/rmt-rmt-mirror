// A lambda over a value class of a primitive (`Qty(Int)`, `Id(Long)`): a parameter the method takes boxed and
// unboxes at each use, and a result it returns boxed. Through a local, a generic function and a non-generic one.
@JvmInline
value class Qty(val units: Int)

@JvmInline
value class Id(val v: Long)

fun <X> applyQ(f: (Qty) -> X, q: Qty): X = f(q)

fun applyQI(f: (Qty) -> Int, q: Qty): Int = f(q) + 1

fun <X> applyI(f: (Id) -> X, i: Id): X = f(i)

fun main() {
    val h: (Qty) -> Int = { it.units * 2 }
    println(h(Qty(3)))
    println(applyQ(h, Qty(4)))
    println(applyQI(h, Qty(5)))
    println(applyQ({ q: Qty -> q.units + 1 }, Qty(6)))
    val r: (Int) -> Qty = { Qty(it + 1) }
    println(applyQ({ q: Qty -> q.units * 10 }, r(7)))
    val ri = { n: Int -> Id(n.toLong() * 3) }
    println(applyI({ i: Id -> i.v + 1 }, ri(8)))
    val ids: (Id) -> Id = { Id(it.v + 10) }
    println(applyI(ids, Id(1)).v)
    println(ids(Id(2)).v)
}
