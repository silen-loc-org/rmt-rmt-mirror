// Primitive receivers of `with` and `apply` (row 15u22c6): constant and arithmetic arguments, Int and Char receivers.
fun main() {
    val r = with(5) { this + 1 }
    println(r)
    println(with(5) { this * 2 })
    val c = with('a') { this }
    println(c)
    val s = with(5) { val q = this + 2; q * 3 }
    println(s)
    with(5) { println(this) }
    7.apply { println(this) }
    val a = 7.apply { println(this + 1) }
    println(a)
    val z = 'c'.apply { println(this) }
    println(z)
    val y = 3
    println(y.apply { println(this) })
    val q = with(y + 1) { this }
    println(q)
}
