// A later inline call after `with` on a `Long` or `Double` argument in the same method (row 15u22c6da).
fun seqDouble() {
    with(2.5) { }
    with(5) { println(this + 1) }
}

fun seqLong(): Int {
    with(5L) { }
    return with(5) { this * 2 }
}

fun letAfter() {
    with(2.5) { }
    5.let { println(it * 3) }
}

fun runAfter() {
    with(2.5) { }
    5.run { println(this - 1) }
}

fun localAfter(): Int {
    with(2.5) { }
    val y = 3
    return y + 1
}

fun valueThen() {
    val w = with(2.5) { }
    println(w)
    with(7) { println(this) }
}

fun twoWide() {
    with(2.5) { println(this) }
    with(5L) { }
    with(6) { println(this) }
}

fun main() {
    seqDouble()
    println(seqLong())
    letAfter()
    runAfter()
    println(localAfter())
    valueThen()
    twoWide()
}
