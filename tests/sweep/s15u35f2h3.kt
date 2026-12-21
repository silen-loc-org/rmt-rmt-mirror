// Row 15u35f2h3: the general suspend lambda path with a captured `this` (`this$0`), a captured `Int` parameter, a class
// element type (`SequenceScope<Vec>`), an element type inferred from the `yield`s, and a `Float` and a `Short` element.
data class Vec(val x: Int, val y: Int)

class Ticker(private val label: String) {
    fun ticks(n: Int): Sequence<String> = sequence {
        for (i in 1..n) {
            yield("$label#$i")
        }
        yield("$label done")
    }
}

class Grid(val w: Int, val h: Int) : Iterable<Vec> {
    override fun iterator(): Iterator<Vec> = sequence {
        for (y in 0 until h) for (x in 0 until w) yield(Vec(x, y))
    }.iterator()
}

class Scale(private val factor: Float) {
    fun scaled(values: List<Float>): Sequence<Float> = sequence {
        for (v in values) yield(v * factor)
    }
}

fun shorts(): Sequence<Short> = sequence {
    var s: Short = 1
    yield(s)
    s = (s + 4).toShort()
    yield(s)
}

fun main() {
    println(Ticker("t").ticks(2).toList())
    println(Grid(2, 3).toList())
    println(Scale(1.5f).scaled(listOf(2f, 4f)).toList())
    println(shorts().toList())
    val names = sequence {
        yield("a")
        yield("bc")
    }
    println(names.map { it.length }.toList())
}
