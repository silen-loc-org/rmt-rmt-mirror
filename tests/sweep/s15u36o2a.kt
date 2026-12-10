// `also` on a primitive in a local's initializer, read as a primitive (row 15u36o2a): lowered, the receiver stays `int`.
fun a1(): Long {
    val q = 5.also { }
    return q + 1L
}

fun a2(): Long {
    val xi = 3
    val q = xi.also { }
    return q.toLong()
}

fun a3(): Long {
    val xl = 7L
    val d = xl.also { println(it) }
    return d + 2L
}

fun a4(): Double {
    val dd = 2.5.also { }
    return dd * 2.0
}

fun main() {
    println(a1())
    println(a2())
    println(a3())
    println(a4())
}
