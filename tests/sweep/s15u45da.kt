fun mk(k: String, v: Int): MutableMap.MutableEntry<String, Int> = object : MutableMap.MutableEntry<String, Int> {
    override val key: String = k
    override val value: Int = v
    override fun setValue(newValue: Int): Int = newValue
}

class Ent(override val key: String, override val value: Int) : Map.Entry<String, Int>

class Mut(override val key: String, override var value: Int) : MutableMap.MutableEntry<String, Int> {
    override fun setValue(newValue: Int): Int {
        val old = value
        value = newValue
        return old
    }
}

fun main() {
    val e = mk("a", 1)
    println(e.key)
    println(e.value)
    println(e.setValue(7))
    val m = HashMap<String, Int>()
    m["a"] = 1
    println(m.containsKey("a"))
    val ab = object : AbstractMap<String, Int>() {
        override val entries: Set<Map.Entry<String, Int>>
            get() = setOf(Ent("x", 2))
    }
    println(ab.containsKey("x"))
    println(ab.get("x"))
    val c = Ent("q", 5)
    println(c.key)
    println(c.value)
    val mu = Mut("w", 4)
    println(mu.setValue(6))
    println(mu.value)
    val list: List<Map.Entry<String, Int>> = listOf(mk("p", 3), c)
    for (x in list) println(x.key + "=" + x.value)
}
