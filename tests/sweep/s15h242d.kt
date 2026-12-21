// generateSequence seeds of generic constructor values, read through a map lambda that returns a primitive.
data class State(val a: Int)

class Box<T>(val v: T)

fun main() {
    val fib = generateSequence(Pair(0, 1)) { p -> Pair(p.second, p.first + p.second) }.take(3).map { it.first }.toList()
    println(fib)
    val longs = generateSequence(Pair(0L, 1L)) { p -> Pair(p.second, p.first + p.second) }.take(4).map { it.first }.toList()
    println(longs)
    val doubles = generateSequence(Pair(0.5, 1.5)) { p -> Pair(p.second, p.first + p.second) }.take(3).map { it.first }.toList()
    println(doubles)
    val bools = generateSequence(Pair(true, false)) { p -> Pair(!p.first, p.second) }.take(3).map { it.first }.toList()
    println(bools)
    val chars = generateSequence(Pair('a', 'b')) { p -> Pair(p.second, p.first) }.take(3).map { it.second }.toList()
    println(chars)
    val same = generateSequence(Pair(0, 1)) { p -> p }.take(3).map { it.first }.toList()
    println(same)
    val triple = generateSequence(Triple(0, 1, 2)) { t -> Triple(t.second, t.third, t.first + t.second) }.take(3).map { it.first }.toList()
    println(triple)
    val boxes = generateSequence(Box(0)) { b -> Box(b.v + 1) }.take(3).map { it.v }.toList()
    println(boxes)
    val ints = generateSequence(1) { if (it < 5) it + 1 else null }.map { it * 2 }.toList()
    println(ints)
    val states = generateSequence(State(0)) { s -> if (s.a < 3) State(s.a + 1) else null }.map { it.a }.toList()
    println(states)
    val typed: (Pair<Int, Int>) -> Pair<Int, Int>? = { p -> Pair(p.second, p.first + p.second) }
    println(typed(Pair(0, 1)))
}
