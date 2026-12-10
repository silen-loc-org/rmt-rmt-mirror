// `run` on a primitive that is the result of an `also` (row 15u36o3): lowered, the `run` reads the receiver as `int`.
fun c1(): Long {
    val xi = 5
    val r = xi.also { }.run { this + 1L }
    return r
}

fun c2(): Double {
    val r = 1.5.also { }.run { this * 2.0 }
    return r
}

fun main() {
    println(c1())
    println(c2())
}
