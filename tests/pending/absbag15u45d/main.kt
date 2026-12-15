class IntBag : AbstractMutableList<Int>() {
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

class TextBag : AbstractMutableList<String>() {
    private val items = ArrayList<String>()

    override val size: Int
        get() = items.size

    override fun get(index: Int): String = items[index]

    override fun set(index: Int, element: String): String = items.set(index, element)

    override fun add(index: Int, element: String) {
        items.add(index, element)
    }

    override fun removeAt(index: Int): String = items.removeAt(index)
}

fun main() {
    val b = IntBag()
    b.add(3)
    b.add(5)
    b.add(0, 7)
    println(b.size)
    println(b[0])
    println(b.set(1, 9))
    println(b.removeAt(2))
    println(b.size)
    println(b[1])
    println(b.contains(9))
    println(b.indexOf(7))
    val t = TextBag()
    t.add("x")
    t.add(0, "w")
    t.add("y")
    println(t.set(2, "z"))
    println(t.removeAt(0))
    println(t.size)
    println(t[0])
    println(t.contains("z"))
    println(t.indexOf("y"))
}
