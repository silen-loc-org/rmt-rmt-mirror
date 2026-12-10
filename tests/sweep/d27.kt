// A generic wrapper that boxes any value, with a value-class payload, mapping and nested wraps.
@JvmInline
value class Meters(val v: Int)

class Box<T>(val content: T) {
    fun <R> map(f: (T) -> R): Box<R> = Box(f(content))
    fun <R> flatMap(f: (T) -> Box<R>): Box<R> = f(content)
    fun unwrapOr(default: T): T = content ?: default
    override fun toString(): String = "Box($content)"
}

fun <T> wrap(x: T): Box<T> = Box(x)

fun <T> wrapAll(xs: List<T>): List<Box<T>> = xs.map { wrap(it) }

fun <T> unwrapAll(boxes: List<Box<T>>): List<T> = boxes.map { it.content }

fun sumMeters(boxes: List<Box<Meters>>): Int = boxes.sumOf { it.content.v }

fun main() {
    val m = wrap(Meters(4))
    println(m)
    println(m.content)
    println(m.map { Meters(it.v * 3) })
    println(m.map { it.v })
    println(m.map { listOf(it) })
    println(m.flatMap { wrap("len${it.v}") })
    println(wrap<Meters?>(null))
    println(wrap<Meters?>(null).unwrapOr(Meters(-1)))
    println(m.unwrapOr(Meters(0)))

    val list = wrapAll(listOf(Meters(1), Meters(2), Meters(3)))
    println(list)
    println(unwrapAll(list))
    println(sumMeters(list))
    println(list.map { it.map { x -> x.v.toDouble() / 2 } })
    println(wrapAll(listOf("a", "b")).map { it.content.uppercase() })

    val nested = wrap(wrap(Meters(9)))
    println(nested)
    println(nested.content.content)
    println(nested.map { it.content.v })
    println(nested.flatMap { it })

    val longs = wrap(12L).map { it * 2 }
    println(longs)
    println(wrap('c').map { it.code })
    println(wrap(true).map { !it })
    println(wrap(1.5f).map { it * 2 })
    println(wrap(null as String?).unwrapOr("fallback"))
    println(wrap(listOf<Meters>()).content.size)
    println(wrap(Pair(Meters(7), 'x')).content.first.v)

    val boxes: List<Box<Any?>> = listOf(wrap(Meters(5)), wrap(null), wrap("txt"), wrap(3))
    println(boxes)
    println(boxes.map { it.content is Meters })
    println(boxes.count { it.content == null })
    println(boxes.mapNotNull { it.content as? Meters })

    val pairs = listOf(1 to wrap(Meters(10)), 2 to wrap(Meters(20)))
    println(pairs)
    println(pairs.toMap().mapValues { it.value.content.v })
    println(pairs.map { (k, b) -> k + b.content.v })
    val lazyBox = Box({ Meters(8) }())
    println(lazyBox.content.v + 1)
}
