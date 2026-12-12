// `putIfAbsent` and `getOrPut` over a map keyed by a value class of the module over `String` (row 15u39e10i2).
@JvmInline
value class Key(val s: String)

fun main() {
    val m = LinkedHashMap<Key, Int>()
    m.putIfAbsent(Key("a"), 1)
    val g = HashMap<Key, MutableList<Int>>()
    g.getOrPut(Key("b")) { mutableList() }.add(2)
    println(m.size)
    println(g.size)
}

fun mutableList(): MutableList<Int> = ArrayList()
