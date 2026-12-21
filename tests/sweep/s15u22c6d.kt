// `with` on a Long or Double argument in several positions, and two in one method (row 15u22c6d).
fun stmt(): Unit {
    with(2.5) { println(this * 2.0) }
    with(5L) { println(this + 1L) }
}

fun valued(): Long {
    val r = with(5L) { this * 3L }
    return r
}

fun local(x: Double): Double {
    val r = with(x) { this + 0.5 }
    return r
}

fun loop() {
    var i = 0
    while (i < 2) {
        with(i.toLong()) { println(this) }
        i++
    }
}

fun main() {
    stmt()
    println(valued())
    println(local(1.25))
    loop()
    val w = with(2.5) { }
    println(w)
    with(5) { println(this) }
    println(with(7L) { this - 1L })
}
