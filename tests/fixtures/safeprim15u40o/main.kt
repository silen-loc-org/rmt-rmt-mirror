// A safe call on an `Int?` local that a lambda reassigns (row 15u40o, sweep `d14`): `acc?.plus(x)` on a captured
// `var acc: Int?`, read in an inlined `map`. kotlinc unboxes the receiver with `Integer.intValue`, no `checkcast`.
fun running(xs: List<Int?>): List<Int?> {
    var acc: Int? = 0
    return xs.map { x ->
        acc = if (x == null) null else acc?.plus(x)
        acc
    }
}
fun plain(a: Int?, b: Int): Int? {
    val r = a?.plus(b)
    return r
}
fun main() {
    println(running(listOf(1, 2, null, 4)))
    println(plain(3, 4)); println(plain(null, 4))
}
