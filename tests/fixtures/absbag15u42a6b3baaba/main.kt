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

fun main() {
    val b = Bag()
    b.add(3)
    b.add(5)
    println(b.size)
    println(b[1])
    println(b.contains(5))
    println(b.indexOf(3))
    println(b.remove(5))
    println(b.lastIndexOf(3))
}
