@JvmInline
value class Key(val s: String)

fun main() {
    val m = LinkedHashMap<Key, Int>()
    m.put(Key("a"), 1)
    println(m.size)
    val l = ArrayList<Key>()
    l.add(Key("q"))
    println(l.size)
}
