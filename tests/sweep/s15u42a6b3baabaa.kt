// `Store : AbstractMutableMap<String, Int>` runs through the inherited Map members with Int values: the
// bridges `remove(String)`, `remove(Object)` with its `instanceof String` guard, `remove(String, int)`,
// `containsKey`, `containsValue(int)`, `get`, `getOrDefault`, and the guard's miss answers (`null`, `false`).
class Store : AbstractMutableMap<String, Int>() {
    private val entriesList = ArrayList<MutableMap.MutableEntry<String, Int>>()

    override val entries: MutableSet<MutableMap.MutableEntry<String, Int>>
        get() = entriesList.toMutableSet()

    override fun put(key: String, value: Int): Int? {
        val old = get(key)
        entriesList.add(object : MutableMap.MutableEntry<String, Int> {
            override val key: String = key
            override val value: Int = value
            override fun setValue(newValue: Int): Int = newValue
        })
        return old
    }
}

fun main() {
    val s = Store()
    s.put("a", 1)
    s.put("b", 2)
    println(s.size)
    println(s.containsKey("a"))
    println(s.containsKey("z"))
    println(s.containsValue(2))
    println(s.containsValue(9))
    println(s.get("b"))
    println(s.getOrDefault("q", 7))
    println(s.getOrDefault("b", 7))
    val m: MutableMap<Any?, Any?> = s as MutableMap<Any?, Any?>
    println(m.containsKey(3))
    println(m.containsValue("x"))
    println(m.get(3))
    println(m.get("a"))
    println(m.remove(3))
    println(m.remove("a"))
    println(s.remove("b", 2))
    println(s.remove("zz", 2))
    println(s.size)
}
