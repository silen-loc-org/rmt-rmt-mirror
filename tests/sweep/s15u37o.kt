// Int range checks as values with member bounds and computed values: the bounds are read into temporaries first.
class Vec(val x: Int, val y: Int)

class Span(val lo: Int, val hi: Int) {
    fun has(v: Int): Boolean = v in lo..hi
    fun at(p: Vec): Boolean = p.x in lo..hi
    fun above(p: Vec): Boolean = p.x in 0..hi
    fun from(p: Vec, s: Int): Boolean = p.x in s..hi
}

fun inRange(x: Int, s: Int, t: Int): Boolean {
    val inside = x in s..t
    return inside
}

fun main() {
    val span = Span(1, 5)
    println(span.has(3))
    println(span.at(Vec(7, 0)))
    println(span.above(Vec(2, 0)))
    println(span.from(Vec(4, 0), 2))
    println(inRange(2, 1, 3))
}
