// `filterIsInstance<Tag>()` over an `Array<Any>` and a `List<Any>` holding value classes of the module
// (row 15u39e10i1 / 15u39e10i2): the elements stay boxed, the check is `instanceof Tag` (derived from kotlinc output).
@JvmInline
value class Tag(val name: String)

fun main() {
    val objs: Array<Any> = arrayOf(1, "s", Tag("t"), 2.0)
    println(objs.filterIsInstance<Tag>())
    val list: List<Any> = listOf(Tag("a"), 3)
    println(list.filterIsInstance<Tag>())
}
