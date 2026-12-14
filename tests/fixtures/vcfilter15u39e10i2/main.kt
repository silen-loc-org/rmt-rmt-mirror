@JvmInline value class Tag(val name: String)
@JvmInline value class Meters(val v: Double)
@JvmInline value class Flag(val bit: Int)

fun combine(vararg flags: Any): Int = flags.size

fun main() {
    val objs: List<Any> = listOf(1, "s", Tag("t"), 2.0, Tag("u"))
    println(objs.filterIsInstance<Tag>())
    println(objs.filterIsInstance<Tag>().size)
    val anyList: List<Any> = listOf(Meters(0.5), 0.5)
    println(anyList.filterIsInstance<Meters>().single().v)
    val mixed: List<Any?> = listOf(Flag(3), null, "x", Flag(4))
    println(mixed.filterIsInstance<Flag>())
    val it2: Iterable<Any> = listOf(Tag("i"), 5)
    println(it2.filterIsInstance<Tag>())
    val preset = arrayOf(Flag(2), Flag(4))
    println(combine(*preset, Flag(0)))
    val a = Array(3) { Flag(it) }
    println(a.toList())
}
