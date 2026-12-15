class Bag : AbstractMutableList<Int>() {
    private val items = ArrayList<Int>()

    override val size: Int
        get() = items.size

    override fun get(index: Int): Int = items[index]

    override fun set(index: Int, element: Int): Int = items.set(index, element)

    override fun add(index: Int, element: Int) {
        items.add(index, element)
    }

    override fun removeAt(index: Int): Int = items.removeAt(index)
}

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
    val b = Bag()
    b.add(3)
    b.add(5)
    println(b.size)
    println(b[1])
    println(b.contains(5))
    println(b.indexOf(3))
    val s = Store()
    s.put("a", 1)
    println(s.size)
    println(s.containsKey("a"))
}
