data class Vec(val x: Int, val y: Int)

class Grid(val w: Int, val h: Int) : Iterable<Vec> {
    override fun iterator(): Iterator<Vec> = sequence {
        for (y in 0 until h) for (x in 0 until w) yield(Vec(x, y))
    }.iterator()
}

fun main() {
    println(Grid(2, 2).toList())
}
