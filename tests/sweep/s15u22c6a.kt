// `apply` on Long and Double receivers in several positions, two per method (row 15u22c6a).
fun main() {
    val x = 2L
    x.apply { println(this + 1) }
    val y = 2.5
    println(y.apply { println(this * 2.0) })
    println(2L.apply { })
    val z = 3L.apply { }
    println(z)
    val w = y.apply { }.apply { }
    println(w)
    println(x.apply { }.toString())
    var i = 0
    while (i < 2) {
        println(i.toLong().apply { })
        i++
    }
}
