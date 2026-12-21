// Row 15u35f2h1: the general state machine (`suspend/transform.rs`) takes straight suspend lambda bodies that the old
// templates did not: Int, Long and String locals live across a suspension point (spilled to I$n, L$n), two locals, a
// local read by a later yield, an iterator with a local, and yieldAll of a range and of a sequence.
fun twoLocals(): Sequence<Int> = sequence {
    val a = 1
    yield(a)
    val b = a + 10
    yield(b)
    yield(a + b)
}

fun longLocal(): Sequence<Long> = sequence {
    val x = 5L
    yield(x)
    yield(x * 2)
}

fun stringLocals(): Sequence<String> = sequence {
    val s = "st"
    yield(s)
    val n = s.length
    yield("n" + n)
}

fun nested(): Sequence<Int> = sequence {
    yield(1)
    yieldAll(1..3)
    val k = 7
    yieldAll(sequenceOf(k, 8))
    yield(k)
}

fun iter(): Iterator<Int> = iterator {
    val a = 2
    yield(a)
    yield(a * 3)
}

fun main() {
    println(twoLocals().toList())
    println(longLocal().toList())
    println(stringLocals().toList())
    println(nested().toList())
    val it = iter()
    while (it.hasNext()) println(it.next())
}
