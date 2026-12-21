// Row 15h254e2: suspend bodies whose locals are inlined (`map`) and whose slots are reused by a `for` loop of another
// kind, and a non-inline `Sequence.map` lambda inside the state machine (its method is the state machine's own).
fun nested() = sequence {
    yieldAll(listOf(1, 2).map { it to it })
    yieldAll(sequenceOf(10, 20).map { 0 to it })
    for (i in 0..2) { val v = if (i % 2 == 0) i * 100 else -i; yield(i to v) }
}

fun inlined() = sequence {
    val m = listOf(1, 2).map { it }
    for (i in 0..2) { yield(i) }
    yield(m.size)
}

fun reused() = sequence {
    val m = listOf(1, 2).map { it to it }
    for (i in 0..2) { yield(i) }
    yield(9)
}

fun main() {
    println(nested().toList())
    println(inlined().toList())
    println(reused().toList())
}
