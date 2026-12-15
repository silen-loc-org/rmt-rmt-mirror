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

class Box : AbstractMutableList<Int>() {
    private val items = ArrayList<Int>()

    override val size: Int
        get() = items.size

    override fun get(index: Int): Int = items[index] * 10

    override fun set(index: Int, element: Int): Int {
        val old = items[index]
        items[index] = element + 1
        return old
    }

    override fun add(index: Int, element: Int) {
        items.add(index, element + 100)
    }

    override fun removeAt(index: Int): Int = items.removeAt(index) - 1
}

fun main() {
    val b = Bag()
    b.add(3)
    b.add(5)
    b.add(0, 7)
    println(b.size)
    println(b[1])
    println(b.contains(5))
    println(b.contains(42))
    println(b.indexOf(3))
    println(b.lastIndexOf(5))
    println(b.remove(5))
    println(b.remove(99))
    println(b.remove(3))
    println(b.size)
    println(b.set(0, 8))
    println(b.removeAt(0))
    val c: MutableList<Int> = b
    println(c.contains(7))
    println(c.indexOf(7))

    val bx = Box()
    bx.add(1)
    bx.add(2)
    println(bx.size)
    println(bx[0])
    println(bx.set(0, 4))
    println(bx.removeAt(1))
    println(bx.contains(101))
    println(bx.indexOf(101))
    println(bx.remove(101))
    println(bx.size)
}
