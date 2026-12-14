@JvmInline value class Tag(val name: String)

fun main() {
    val objs: Array<Any> = arrayOf(1, "s", Tag("t"), 2.0)
    println(objs.toList())
    println(objs.filterIsInstance<Tag>())
    println(objs.filterIsInstance<Tag>().size)
}
