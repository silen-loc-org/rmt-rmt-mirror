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
    println(s.size)
    println(s.containsKey("a"))
    println(s.containsValue(1))
    println(s.remove("a"))
    println(s.size)
}
