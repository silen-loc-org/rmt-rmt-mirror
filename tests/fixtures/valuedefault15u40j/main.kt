@JvmInline
value class V(val x: Int)

class E(val a: V, val b: Int = 0)

class H(val a: V, val b: Int = 3, val c: String = "c")

fun main() {
    val e = E(V(1))
    val f = E(V(1), 2)
    val h = H(V(1))
    println(e.a.x + e.b + f.b + h.b)
    println(h.c)
}
