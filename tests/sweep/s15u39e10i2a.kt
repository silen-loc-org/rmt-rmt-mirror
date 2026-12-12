// Value classes of the module given to library generics: `map` over an `Array` of one (its lambda unboxes the
// erased element), `put` and `add` of one (boxed by `box-impl`), `getOrPut` over a `HashMap` keyed by one (rows 15u39e10i1, 15u39e10i2).
@JvmInline
value class Tag(val name: String)

@JvmInline
value class Key(val s: String)

fun names(tags: Array<Tag>): List<String> = tags.map { it.name }

fun main() {
    val arr = arrayOf(Tag("x"), Tag("y"))
    println(arr.map { it.name })
    println(names(arr))
    val m = LinkedHashMap<Key, Int>()
    m.put(Key("a"), 1)
    m.putIfAbsent(Key("a"), 2)
    val l = ArrayList<Key>()
    l.add(Key("q"))
    println(m.size)
    println(l.size)
    val g = HashMap<Key, MutableList<Int>>()
    g.getOrPut(Key("b")) { ArrayList() }.add(2)
    println(g.size)
}
