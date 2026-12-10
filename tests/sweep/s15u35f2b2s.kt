// Sequences: a `String` local read by a later yield is kept across the suspension points (row 15u35f2b2).
fun words(): Sequence<Int> = sequence {
    val s = "hello"
    yield(s.length)
    yield(2)
    yield(s.length)
}

fun tail(): Sequence<Int> = sequence {
    val t = "ab"
    yield(t.length)
    yield(3)
}

fun main() {
    println(words().toList())
    println(tail().toList())
}
